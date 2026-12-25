use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use log::{info, warn};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::http::{fetch_url_with_fallback, get_effective_proxy, stream_response_to_file};
use crate::state::{AppEvent, AppState, EngineStatus, EventSender};
use crate::utils::get_engine_path;

#[derive(Deserialize, Debug)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize, Debug)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// GitHub Releases API 提供的 "sha256:<hex>"，缺失时仅告警不硬阻断下载
    #[serde(default)]
    digest: Option<String>,
}

/// 按目标平台与架构精确匹配引擎发布资产文件名（避免子串误匹配 `.sha256`/`.sig`/`.zip`）。
/// Windows ARM64 优先原生资产，缺失时回退 x86_64 以兼容系统仿真运行。
fn select_engine_asset<'a>(
    assets: &'a [Asset],
    tag_name: &str,
    target_os: &str,
    arch: &str,
) -> Result<&'a Asset, String> {
    let version = tag_name.trim_start_matches('v');
    let candidates: Vec<String> = match (target_os, arch) {
        ("windows", "x86_64") => {
            vec![format!("miniserve-{version}-x86_64-pc-windows-msvc.exe")]
        }
        ("windows", "aarch64") => vec![
            format!("miniserve-{version}-aarch64-pc-windows-msvc.exe"),
            format!("miniserve-{version}-x86_64-pc-windows-msvc.exe"),
        ],
        ("linux", "x86_64") => {
            vec![format!("miniserve-{version}-x86_64-unknown-linux-musl")]
        }
        ("linux", "aarch64") => {
            vec![format!("miniserve-{version}-aarch64-unknown-linux-musl")]
        }
        ("macos", "x86_64") => {
            vec![format!("miniserve-{version}-x86_64-apple-darwin")]
        }
        ("macos", "aarch64") => {
            vec![format!("miniserve-{version}-aarch64-apple-darwin")]
        }
        _ => return Err(format!("Unsupported platform: {target_os}-{arch}")),
    };

    for expected in &candidates {
        if let Some(asset) = assets.iter().find(|a| a.name == *expected) {
            return Ok(asset);
        }
    }
    Err(format!("No matching binary found: {}", candidates[0]))
}

/// 流式校验已下载文件的 SHA-256 是否与 `sha256:<hex>` 一致。
fn verify_sha256(path: &Path, expected_digest: &str) -> Result<(), String> {
    let expected = expected_digest
        .strip_prefix("sha256:")
        .ok_or_else(|| "DIGEST_FORMAT_UNSUPPORTED".to_string())?;
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("DIGEST_FORMAT_UNSUPPORTED".into());
    }

    let mut file = File::open(path).map_err(|e| format!("DIGEST_READ_FAILED:{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf)
            .map_err(|e| format!("DIGEST_READ_FAILED:{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let actual: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err("DIGEST_MISMATCH".into())
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Run `miniserve --version` and return the raw version string (e.g. "miniserve 0.27.0").
pub fn get_engine_version(path: &Path) -> Option<String> {
    let mut cmd = Command::new(path);
    cmd.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|v| !v.is_empty())
}

pub async fn get_engine_status(state: &AppState) -> Result<EngineStatus, String> {
    let path = get_engine_path();
    let exists = path.exists();
    let version = if exists {
        let cached = {
            let cache_guard = state
                .engine_version_cache
                .lock()
                .map_err(|e| e.to_string())?;
            cache_guard.clone()
        };
        if let Some(cached) = cached {
            Some(cached)
        } else {
            let probe_path = path.clone();
            let v = tokio::task::spawn_blocking(move || get_engine_version(&probe_path))
                .await
                .map_err(|e| e.to_string())?;
            if let Some(ver) = v.clone() {
                if let Ok(mut cache) = state.engine_version_cache.lock() {
                    *cache = Some(ver);
                }
            }
            v
        }
    } else {
        None
    };

    Ok(EngineStatus {
        exists,
        version,
        path: path.to_string_lossy().to_string(),
    })
}

pub async fn download_engine(
    state: &AppState,
    events: Option<EventSender>,
) -> Result<String, String> {
    {
        let child_guard = state.child.lock().map_err(|e| e.to_string())?;
        if child_guard.is_some() {
            return Err("服务正在运行中，请先停止服务再更新引擎".into());
        }
    }

    let effective_proxy = get_effective_proxy();
    let api_url = "https://api.github.com/repos/svenstaro/miniserve/releases/latest";

    let response =
        fetch_url_with_fallback(api_url, effective_proxy.as_deref(), false, None).await?;
    if !response.status().is_success() {
        let err_text = response.text().await.unwrap_or_default();
        #[derive(Deserialize, Debug)]
        struct GithubError {
            message: String,
        }
        let msg = serde_json::from_str::<GithubError>(&err_text)
            .map(|e| e.message)
            .unwrap_or(err_text);
        return Err(format!("获取版本失败: {}", msg));
    }

    let release: Release = response.json().await.map_err(|e| e.to_string())?;

    let dest_path = get_engine_path();
    if let Some(current_ver) = dest_path
        .exists()
        .then(|| get_engine_version(&dest_path))
        .flatten()
    {
        let current_num = current_ver.replace("miniserve ", "");
        let latest_ver = release.tag_name.trim_start_matches('v');
        if current_num == latest_ver {
            return Ok(format!("已是最新版本 (v{})", latest_ver));
        }
    }

    let asset = select_engine_asset(
        &release.assets,
        &release.tag_name,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )?;

    if !asset.browser_download_url.starts_with("https://") {
        return Err("INSECURE_DOWNLOAD_URL".into());
    }

    let response = fetch_url_with_fallback(
        &asset.browser_download_url,
        effective_proxy.as_deref(),
        true,
        Some(Duration::from_secs(30)),
    )
    .await?;

    // 直连回退分支不校验 HTTP 状态码，必须在此拦截非 2xx 响应以免错误页覆盖已有引擎
    if !response.status().is_success() {
        return Err(format!("DOWNLOAD_FAILED:HTTP {}", response.status()));
    }

    let bin_dir = dest_path
        .parent()
        .ok_or_else(|| "引擎路径无父目录".to_string())?
        .to_path_buf();
    fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;

    let tmp_path = bin_dir.join(format!("miniserve.{}.tmp", uuid::Uuid::new_v4()));
    let file = File::create(&tmp_path).map_err(|e| e.to_string())?;

    let mut last_emit = Instant::now();
    let mut last_pct = 0.0_f64;

    let stream_result =
        stream_response_to_file(response, file, move |_chunk, downloaded, total_size| {
            let pct = if total_size > 0 {
                (downloaded as f64 / total_size as f64) * 100.0
            } else {
                0.0
            };
            if last_emit.elapsed().as_millis() >= 80
                || (pct - last_pct).abs() >= 1.0
                || (total_size > 0 && downloaded == total_size)
            {
                last_emit = Instant::now();
                last_pct = pct;
                if let Some(ref tx) = events {
                    let _ = tx.send(AppEvent::EngineDownloadProgress(pct));
                }
            }
        })
        .await;

    if let Err(e) = stream_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    if let Some(expected_digest) = asset.digest.as_deref() {
        let verify_path = tmp_path.clone();
        let digest_owned = expected_digest.to_string();
        let verify_result =
            tokio::task::spawn_blocking(move || verify_sha256(&verify_path, &digest_owned))
                .await
                .map_err(|e| format!("DIGEST_READ_FAILED:{e}"))
                .and_then(|r| r);
        if let Err(e) = verify_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
    } else {
        warn!(
            "引擎发布资产 {} 未提供 digest，跳过 SHA-256 校验",
            asset.name
        );
    }

    if let Err(e) = fs::rename(&tmp_path, &dest_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }

    if let Ok(mut cache) = state.engine_version_cache.lock() {
        *cache = None;
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dest_path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dest_path, perms).map_err(|e| e.to_string())?;
    }

    info!(
        "Engine downloaded to {} (tag: {})",
        dest_path.display(),
        release.tag_name
    );
    Ok(format!(
        "{} (v{})",
        dest_path.to_string_lossy(),
        release.tag_name
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_asset(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            browser_download_url: format!("https://example.com/{name}"),
            digest: None,
        }
    }

    #[test]
    fn test_select_engine_asset_exact_and_arch() {
        let assets = vec![
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.exe.sha256"),
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.exe.sig"),
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.zip"),
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.exe"),
            make_asset("miniserve-0.35.0-x86_64-unknown-linux-musl"),
            make_asset("miniserve-0.35.0-aarch64-unknown-linux-musl"),
            make_asset("miniserve-0.35.0-x86_64-apple-darwin"),
            make_asset("miniserve-0.35.0-aarch64-apple-darwin"),
        ];

        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "windows", "x86_64")
                .unwrap()
                .name,
            "miniserve-0.35.0-x86_64-pc-windows-msvc.exe"
        );
        // Windows ARM64 无原生资产时回退 x86_64
        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "windows", "aarch64")
                .unwrap()
                .name,
            "miniserve-0.35.0-x86_64-pc-windows-msvc.exe"
        );
        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "linux", "x86_64")
                .unwrap()
                .name,
            "miniserve-0.35.0-x86_64-unknown-linux-musl"
        );
        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "linux", "aarch64")
                .unwrap()
                .name,
            "miniserve-0.35.0-aarch64-unknown-linux-musl"
        );
        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "macos", "x86_64")
                .unwrap()
                .name,
            "miniserve-0.35.0-x86_64-apple-darwin"
        );
        assert_eq!(
            select_engine_asset(&assets, "v0.35.0", "macos", "aarch64")
                .unwrap()
                .name,
            "miniserve-0.35.0-aarch64-apple-darwin"
        );

        // Windows ARM64 有原生资产时优先原生
        let mut with_win_arm = assets;
        with_win_arm.push(make_asset("miniserve-0.35.0-aarch64-pc-windows-msvc.exe"));
        assert_eq!(
            select_engine_asset(&with_win_arm, "v0.35.0", "windows", "aarch64")
                .unwrap()
                .name,
            "miniserve-0.35.0-aarch64-pc-windows-msvc.exe"
        );

        // 仅有同前缀附属文件时不得误匹配
        let sidecars = vec![
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.exe.sha256"),
            make_asset("miniserve-0.35.0-x86_64-pc-windows-msvc.zip"),
        ];
        assert!(select_engine_asset(&sidecars, "v0.35.0", "windows", "x86_64").is_err());

        // 不支持的平台报错
        assert!(select_engine_asset(&with_win_arm, "v0.35.0", "freebsd", "x86_64").is_err());
    }

    #[test]
    fn test_verify_sha256() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("sample.bin");
        fs::write(&file_path, b"hello").unwrap();
        let expected_lower =
            "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let expected_upper =
            "sha256:2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824";

        assert!(verify_sha256(&file_path, expected_lower).is_ok());
        assert!(verify_sha256(&file_path, expected_upper).is_ok());
        assert_eq!(
            verify_sha256(
                &file_path,
                "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            ),
            Err("DIGEST_MISMATCH".into())
        );
        assert_eq!(
            verify_sha256(&file_path, "md5:2cf24dba"),
            Err("DIGEST_FORMAT_UNSUPPORTED".into())
        );
        assert_eq!(
            verify_sha256(&file_path, "sha256:not-a-valid-hex"),
            Err("DIGEST_FORMAT_UNSUPPORTED".into())
        );
        assert_eq!(
            verify_sha256(
                &file_path,
                "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b982z"
            ),
            Err("DIGEST_FORMAT_UNSUPPORTED".into())
        );
    }
}

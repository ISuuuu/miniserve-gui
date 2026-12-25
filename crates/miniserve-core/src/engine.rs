use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use log::info;
use serde::Deserialize;

use crate::http::{fetch_url_with_fallback, get_effective_proxy, stream_response_to_file};
use crate::state::{AppEvent, AppState, EngineStatus, EventSender};
use crate::utils::get_engine_path;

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

    #[derive(Deserialize, Debug)]
    struct Release {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize, Debug)]
    struct Asset {
        name: String,
        browser_download_url: String,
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

    let target_os = std::env::consts::OS;
    let pattern = match target_os {
        "windows" => "x86_64-pc-windows-msvc",
        "linux" => "x86_64-unknown-linux-musl",
        "macos" => {
            if std::env::consts::ARCH == "aarch64" {
                "aarch64-apple-darwin"
            } else {
                "x86_64-apple-darwin"
            }
        }
        _ => return Err("Unsupported OS".into()),
    };

    let asset = release
        .assets
        .iter()
        .find(|a| a.name.contains(pattern))
        .ok_or("No matching binary found")?;

    let response = fetch_url_with_fallback(
        &asset.browser_download_url,
        effective_proxy.as_deref(),
        true,
        Some(Duration::from_secs(30)),
    )
    .await?;

    let bin_dir = dest_path
        .parent()
        .ok_or_else(|| "引擎路径无父目录".to_string())?
        .to_path_buf();
    fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;

    let tmp_path = bin_dir.join("miniserve.tmp");
    let file = File::create(&tmp_path).map_err(|e| e.to_string())?;

    let mut last_emit = Instant::now();
    let mut last_pct = 0.0_f64;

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
    .await?;

    fs::rename(&tmp_path, &dest_path).map_err(|e| e.to_string())?;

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

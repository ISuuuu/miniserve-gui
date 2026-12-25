use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use log::info;
use serde::Deserialize;

use crate::http::{fetch_url_with_fallback, get_effective_proxy, stream_response_to_file};
use crate::state::{AppEvent, EventSender};

pub const UPDATER_ENDPOINT: &str =
    "https://github.com/ISuuuu/miniserve-gui/releases/latest/download/latest.json";

/// 与旧版 tauri.conf.json plugins.updater.pubkey 完全一致（Key ID: 83B99EDB1151390B）
pub const UPDATER_PUBKEY_B64: &str =
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDgzQjk5RURCMTE1MTM5MEIKUldRTE9WRVIyNTY1Z3pVZWRIQzh1bythRWZ3bWJsdTdoeS9uUTEvL0ZBa3I1bXZEd1o3cWpRbTYK";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageType {
    Installer,
    Portable,
    AppImage,
    Deb,
    Unknown,
}

impl PackageType {
    pub fn as_str(self) -> &'static str {
        match self {
            PackageType::Installer => "installer",
            PackageType::Portable => "portable",
            PackageType::AppImage => "appimage",
            PackageType::Deb => "deb",
            PackageType::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AvailableUpdate {
    pub version: String,
    pub notes: String,
    pub pub_date: String,
    pub url: String,
    pub signature: String,
    pub platform_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallOutcome {
    /// 后台更新器/helper 已拉起，调用方必须立即退出当前进程以释放文件锁
    ExitImmediately,
    /// 覆盖完成，调用方需在清理资源并释放单实例锁后拉起指定路径并退出
    RelaunchPath(std::path::PathBuf),
}

#[derive(Debug, Deserialize)]
struct UpdateManifest {
    #[serde(default)]
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    pub_date: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    platforms: std::collections::HashMap<String, PlatformEntry>,
}

#[derive(Debug, Deserialize)]
struct PlatformEntry {
    url: String,
    #[serde(default)]
    signature: String,
}

pub fn get_package_type() -> PackageType {
    #[cfg(target_os = "linux")]
    {
        if std::env::var("APPIMAGE").is_ok() {
            return PackageType::AppImage;
        }
        return PackageType::Deb;
    }

    #[cfg(target_os = "windows")]
    {
        if crate::utils::is_portable() {
            return PackageType::Portable;
        }
        PackageType::Installer
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    PackageType::Unknown
}

pub fn current_platform_key(package_type: PackageType) -> String {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "darwin",
        _ => "linux",
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        _ => "x86_64",
    };
    if package_type == PackageType::Portable {
        format!("{os}-{arch}-portable")
    } else {
        format!("{os}-{arch}")
    }
}

/// 格式化 NSIS `/D=` 目录参数（NSIS 要求不得加引号且必须位于命令行末尾）。
pub fn format_nsis_dir_arg(dir: &Path) -> String {
    format!("/D={}", dir.display())
}

/// 构造 NSIS 静默升级命令行参数字符串（`/D=` 必须位于末尾且不加双引号）。
pub fn format_nsis_installer_params(install_dir: Option<&Path>) -> String {
    match install_dir {
        Some(dir) => format!("/S /R {}", format_nsis_dir_arg(dir)),
        None => "/S /R".to_string(),
    }
}

/// 清理超过 24 小时的过期临时安装包（`miniserve-update-*`）。
pub fn cleanup_stale_update_temps() {
    const PREFIX: &str = "miniserve-update-";
    const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let is_stale_file = entry.file_type().is_ok_and(|kind| kind.is_file())
            && entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(PREFIX))
            && entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age >= MAX_AGE);
        if is_stale_file {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn compare_prerelease(r_pre: &str, c_pre: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let r_parts: Vec<&str> = r_pre.split('.').collect();
    let c_parts: Vec<&str> = c_pre.split('.').collect();
    for (r, c) in r_parts.iter().zip(c_parts.iter()) {
        let ord = match (r.parse::<u64>(), c.parse::<u64>()) {
            (Ok(rn), Ok(cn)) => rn.cmp(&cn),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => r.cmp(c),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    r_parts.len().cmp(&c_parts.len())
}

/// 比较版本号（忽略 `v` 前缀与 `+build` 元数据，并按 SemVer 2.0.0 规则比较预发布后缀）。
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let clean_remote = remote
        .trim()
        .trim_start_matches('v')
        .split('+')
        .next()
        .unwrap_or("")
        .trim();
    let clean_current = current
        .trim()
        .trim_start_matches('v')
        .split('+')
        .next()
        .unwrap_or("")
        .trim();
    if clean_remote.is_empty() || clean_current.is_empty() {
        return false;
    }

    let (r_main, r_pre) = match clean_remote.split_once('-') {
        Some((main, pre)) if !pre.is_empty() => (main, Some(pre)),
        Some((main, _)) => (main, None),
        None => (clean_remote, None),
    };
    let (c_main, c_pre) = match clean_current.split_once('-') {
        Some((main, pre)) if !pre.is_empty() => (main, Some(pre)),
        Some((main, _)) => (main, None),
        None => (clean_current, None),
    };

    let r_parts: Vec<u64> = r_main
        .split('.')
        .map(|n| n.parse::<u64>().unwrap_or(0))
        .collect();
    let c_parts: Vec<u64> = c_main
        .split('.')
        .map(|n| n.parse::<u64>().unwrap_or(0))
        .collect();
    let max_len = r_parts.len().max(c_parts.len());

    for i in 0..max_len {
        let r = *r_parts.get(i).unwrap_or(&0);
        let c = *c_parts.get(i).unwrap_or(&0);
        if r > c {
            return true;
        }
        if r < c {
            return false;
        }
    }

    match (r_pre, c_pre) {
        (None, Some(_)) => true,
        (Some(_), None) => false,
        (None, None) => false,
        (Some(rp), Some(cp)) => compare_prerelease(rp, cp).is_gt(),
    }
}

/// 将 base64 编码的 minisign 文本解码为明文字符串；若已经是明文则原样返回。
pub fn base64_to_string(s: &str) -> Result<String, String> {
    use base64::Engine;
    let trimmed = s.trim();
    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let s_clean: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(&s_clean)
        .map_err(|e| format!("BASE64_DECODE_FAILED:{}", e))?;
    String::from_utf8(decoded).map_err(|e| format!("UTF8_DECODE_FAILED:{}", e))
}

/// 验证下载文件的 minisign 签名。
pub fn verify_signature(data: &[u8], signature_b64: &str, pubkey_b64: &str) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};
    let pubkey_str =
        base64_to_string(pubkey_b64).map_err(|e| format!("PUBKEY_PARSE_FAILED:{}", e))?;
    let public_key =
        PublicKey::decode(&pubkey_str).map_err(|e| format!("PUBKEY_PARSE_FAILED:{}", e))?;

    let sig_str =
        base64_to_string(signature_b64).map_err(|e| format!("SIGNATURE_PARSE_FAILED:{}", e))?;
    let signature =
        Signature::decode(&sig_str).map_err(|e| format!("SIGNATURE_PARSE_FAILED:{}", e))?;

    public_key
        .verify(data, &signature, true)
        .map_err(|_| "SIGNATURE_INVALID".into())
}

pub async fn fetch_update_manifest(url: &str) -> Result<serde_json::Value, String> {
    let effective_proxy = get_effective_proxy();
    let response = fetch_url_with_fallback(url, effective_proxy.as_deref(), false, None).await?;
    if !response.status().is_success() {
        return Err(format!("MANIFEST_FETCH_FAILED:{}", response.status()));
    }
    response
        .json()
        .await
        .map_err(|e| format!("MANIFEST_PARSE_FAILED:{}", e))
}

fn select_update_from_manifest(
    json: serde_json::Value,
    current_version: &str,
    pkg_type: PackageType,
    platform_key: &str,
) -> Result<Option<AvailableUpdate>, String> {
    let manifest: UpdateManifest =
        serde_json::from_value(json).map_err(|e| format!("MANIFEST_PARSE_FAILED:{}", e))?;

    let latest_version = manifest.version.trim().trim_start_matches('v').to_string();
    if latest_version.is_empty() || !is_newer_version(&latest_version, current_version) {
        return Ok(None);
    }

    let (url, signature) = match manifest.platforms.get(platform_key) {
        Some(entry) if !entry.url.trim().is_empty() => (entry.url.clone(), entry.signature.clone()),
        _ => {
            if pkg_type != PackageType::Deb {
                log::warn!(
                    "更新清单 v{latest_version} 缺少平台 {platform_key} 的有效下载地址，忽略此次更新提示"
                );
                return Ok(None);
            }
            (String::new(), String::new())
        }
    };

    let notes = if !manifest.notes.is_empty() {
        manifest.notes
    } else {
        manifest.body
    };
    let pub_date = if !manifest.pub_date.is_empty() {
        manifest.pub_date
    } else {
        manifest.date
    };

    Ok(Some(AvailableUpdate {
        version: latest_version,
        notes,
        pub_date,
        url,
        signature,
        platform_key: platform_key.to_string(),
    }))
}

pub async fn check_for_update(current_version: &str) -> Result<Option<AvailableUpdate>, String> {
    let json = fetch_update_manifest(UPDATER_ENDPOINT).await?;
    let pkg_type = get_package_type();
    let platform_key = current_platform_key(pkg_type);
    select_update_from_manifest(json, current_version, pkg_type, &platform_key)
}

#[cfg(windows)]
fn launch_windows_installer(
    installer_path: &Path,
    install_dir: Option<&Path>,
) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn to_wide_null(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    let verb = to_wide_null(std::ffi::OsStr::new("runas"));
    let file = to_wide_null(installer_path.as_os_str());
    let params_str = format_nsis_installer_params(install_dir);
    let params = to_wide_null(std::ffi::OsStr::new(&params_str));

    // ShellExecuteW 可触发 UAC 提权对话框启动 requireAdministrator 安装器，
    // 避免 Command::spawn() 直接报错 ERROR_ELEVATION_REQUIRED (740)。
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code <= 32 {
        return Err(if code == 5 || code == 1223 {
            format!("INSTALLER_LAUNCH_FAILED:UAC 权限提升被取消或拒绝 (code={code})")
        } else {
            format!("INSTALLER_LAUNCH_FAILED:ShellExecuteW failed (code={code})")
        });
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn run_pkexec_appimage_replace(
    target_path: &str,
    source_path: &str,
    final_path: &str,
) -> Result<std::process::Output, String> {
    std::process::Command::new("pkexec")
        .args([
            "sh",
            "-c",
            "set -e; rm -f -- \"$1\"; install -m 0755 -- \"$2\" \"$3\"",
            "miniserve-gui-update",
            target_path,
            source_path,
            final_path,
        ])
        .output()
        .map_err(|e| format!("PKEXEC_FAILED:{}", e))
}

#[cfg(target_os = "linux")]
fn try_replace_appimage_unprivileged(
    target_path: &Path,
    source_path: &Path,
    final_path: &Path,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let target_dir = final_path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid target dir")
    })?;
    let staged_path = target_dir.join(format!(
        ".miniserve-update-new-{}.AppImage",
        uuid::Uuid::new_v4()
    ));

    let result = (|| -> std::io::Result<()> {
        fs::copy(source_path, &staged_path)?;
        let mut perms = fs::metadata(&staged_path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&staged_path, perms)?;
        fs::rename(&staged_path, final_path)?;
        if target_path != final_path {
            let _ = fs::remove_file(target_path);
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&staged_path);
    }
    result
}

pub async fn download_and_install_update(
    update: &AvailableUpdate,
    events: Option<EventSender>,
) -> Result<InstallOutcome, String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var("APPIMAGE").is_err() {
            return Err("NON_PORTABLE_INSTALL".into());
        }
    }

    if update.url.is_empty() {
        return Err(format!("PLATFORM_NOT_AVAILABLE:{}", update.platform_key));
    }

    #[cfg(windows)]
    if crate::utils::is_portable() {
        crate::portable_updater::ensure_exe_dir_writable()?;
    }

    info!("开始下载更新 v{}: {}", update.version, update.url);
    let effective_proxy = get_effective_proxy();

    let response = fetch_url_with_fallback(
        &update.url,
        effective_proxy.as_deref(),
        true,
        Some(Duration::from_secs(30)),
    )
    .await?;

    if !response.status().is_success() {
        return Err(format!("DOWNLOAD_FAILED:HTTP {}", response.status()));
    }

    let ext = Path::new(update.url.rsplit('/').next().unwrap_or("update"))
        .extension()
        .unwrap_or(std::ffi::OsStr::new("exe"));
    let temp_file = tempfile::Builder::new()
        .prefix("miniserve-update-")
        .suffix(&format!(".{}", ext.to_string_lossy()))
        .tempfile_in(std::env::temp_dir())
        .map_err(|e| format!("TEMP_FILE_FAILED:{}", e))?;

    let file = temp_file
        .reopen()
        .map_err(|e| format!("TEMP_FILE_OPEN_FAILED:{}", e))?;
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
                let _ = tx.send(AppEvent::UpdateDownloadProgress {
                    downloaded,
                    total: total_size,
                });
            }
        }
    })
    .await?;

    if update.signature.is_empty() {
        return Err("SIGNATURE_MISSING".into());
    }
    let verify_path = temp_file.path().to_path_buf();
    let signature = update.signature.clone();
    tokio::task::spawn_blocking(move || {
        let file_bytes = fs::read(&verify_path).map_err(|e| format!("READ_TEMP_FAILED:{e}"))?;
        verify_signature(&file_bytes, &signature, UPDATER_PUBKEY_B64)
    })
    .await
    .map_err(|e| format!("READ_TEMP_FAILED:{e}"))??;
    info!("签名验证通过");
    info!("更新已下载到: {:?}", temp_file.path());

    #[cfg(windows)]
    {
        if crate::utils::is_portable() {
            // stage_archive 已解压到独立 work_dir，temp_file 随后 drop 清理原始 zip
            let staged = crate::portable_updater::stage_archive(temp_file.path())?;
            crate::portable_updater::apply_staged(&staged)?;
            return Ok(InstallOutcome::ExitImmediately);
        }

        let install_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));

        // ShellExecuteW 为异步拉起，必须保留临时安装包直至安装程序自行运行完毕
        let (_, installer_path) = temp_file
            .keep()
            .map_err(|e| format!("TEMP_FILE_FAILED:{}", e.error))?;

        if let Err(err) = launch_windows_installer(&installer_path, install_dir.as_deref()) {
            let _ = fs::remove_file(&installer_path);
            return Err(err);
        }

        info!("安装程序已启动，准备退出当前进程以释放文件锁");
        Ok(InstallOutcome::ExitImmediately)
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;

        let temp_path = temp_file.into_temp_path();
        let source_path = temp_path.to_string_lossy().to_string();

        info!("执行 AppImage 替换...");
        let mut perms = fs::metadata(&temp_path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&temp_path, perms).map_err(|e| e.to_string())?;

        let target_path = if let Ok(appimage_path) = std::env::var("APPIMAGE") {
            appimage_path
        } else {
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string()
        };

        let target_path_buf = std::path::PathBuf::from(&target_path);
        let target_dir = target_path_buf
            .parent()
            .ok_or_else(|| "APPIMAGE_PATH_INVALID".to_string())?;
        let raw_name = update
            .url
            .rsplit('/')
            .next()
            .filter(|name| name.ends_with(".AppImage"))
            .ok_or("APPIMAGE_URL_PARSE_FAILED")?;
        let final_name = Path::new(raw_name)
            .file_name()
            .ok_or("APPIMAGE_NAME_INVALID")?;
        let final_path_buf = target_dir.join(final_name);
        let final_path = final_path_buf.to_string_lossy().to_string();

        // 优先尝试普通用户直接替换（保留文件属主），仅在无权限时回退 pkexec
        let replaced_unprivileged = {
            let target_bg = target_path_buf.clone();
            let source_bg = temp_path.to_path_buf();
            let final_bg = final_path_buf.clone();
            tokio::task::spawn_blocking(move || {
                try_replace_appimage_unprivileged(&target_bg, &source_bg, &final_bg)
            })
            .await
            .map_err(|e| format!("INSTALL_FAILED:{e}"))?
        };

        if let Err(err) = replaced_unprivileged {
            log::warn!("普通权限替换 AppImage 失败 ({err})，回退到 pkexec");
            let final_path_bg = final_path.clone();
            let output = tokio::task::spawn_blocking(move || {
                run_pkexec_appimage_replace(&target_path, &source_path, &final_path_bg)
            })
            .await
            .map_err(|e| format!("INSTALL_FAILED:{e}"))??;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                log::error!("pkexec 失败: {}", stderr);
                return Err(format!("INSTALL_FAILED:{}", stderr.trim()));
            }
        }

        info!("更新安装成功");
        if let Err(e) = crate::autostart::sync_for_path(Path::new(&final_path)) {
            log::warn!("更新后同步开机自启路径失败: {}", e);
        }
        Ok(InstallOutcome::RelaunchPath(final_path_buf))
    }

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;

        let temp_path = temp_file.into_temp_path();
        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let target_path = current_exe.to_string_lossy().to_string();
        fs::copy(&temp_path, &target_path).map_err(|e| format!("REPLACE_FAILED:{}", e))?;
        Command::new("chmod")
            .args(["+x", &target_path])
            .status()
            .ok();
        Ok(InstallOutcome::RelaunchPath(current_exe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_nsis_dir_arg() {
        let dir = Path::new(r"C:\Program Files\miniserve-gui");
        let arg = format_nsis_dir_arg(dir);
        assert_eq!(arg, r"/D=C:\Program Files\miniserve-gui");
        assert!(!arg.starts_with('"'));
        assert!(!arg.ends_with('"'));
    }

    #[test]
    fn test_format_nsis_installer_params() {
        let dir = Path::new(r"C:\Program Files\miniserve-gui");
        assert_eq!(
            format_nsis_installer_params(Some(dir)),
            r"/S /R /D=C:\Program Files\miniserve-gui"
        );
        assert_eq!(format_nsis_installer_params(None), "/S /R");
    }

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("v0.9.0", "0.8.2"));
        assert!(is_newer_version("1.0.0", "v0.9.9"));
        assert!(is_newer_version("0.8.10", "0.8.2"));
        assert!(!is_newer_version("v0.8.2", "0.8.2"));
        assert!(!is_newer_version("0.8.1", "0.8.2"));
        assert!(!is_newer_version("0.8.2-beta.1", "0.8.2"));
        assert!(!is_newer_version("", "0.8.2"));
        // 预览版升正式版
        assert!(is_newer_version("0.9.0", "0.9.0-beta.1"));
        assert!(is_newer_version("v0.9.0", "0.9.0-rc.1"));
        // 预发布版本之间比较
        assert!(is_newer_version("0.9.0-beta.2", "0.9.0-beta.1"));
        assert!(is_newer_version("0.9.0-beta.10", "0.9.0-beta.2"));
        assert!(is_newer_version("0.9.0-rc.1", "0.9.0-beta.2"));
        assert!(!is_newer_version("0.9.0-beta.1", "0.9.0-beta.1"));
        assert!(!is_newer_version("0.9.0-alpha.1", "0.9.0-beta.1"));
    }

    #[test]
    fn test_pubkey_and_signature_decoding() {
        let sig_b64 = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRTE9WRVIyNTY1Z3c5d1VUZ2txLzY4QVVoR1lWK0YvYitaeEJnazArSDNHUkJrVmdPVzcxb0xpZ1gySEJvTEJvNG5BbEdmQmFqMHVnRVF0dmZLNEFNaTRKZ0tUclo1RFE0PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzkxMDAyMDE4CWZpbGU6bWluaXNlcnZlLWd1aV92MC44LjJfcG9ydGFibGVfeDY0LnppcApWSW0xSDJMUVlIY2pZVEZRR2NFbWxERkpSMEtIeWMxall6NEh1U2Q0UUdpR2I2UUx1ajNXNzJvQXk2bjRlTUQ2ZGNLdk9wak96UDV1R1BMS1pFY2ZBdz09Cg==";

        let pubkey_str =
            base64_to_string(UPDATER_PUBKEY_B64).expect("pubkey base64 decode should succeed");
        let pubkey =
            minisign_verify::PublicKey::decode(&pubkey_str).expect("pubkey decode should succeed");
        assert_eq!(
            pubkey.untrusted_comment(),
            Some("untrusted comment: minisign public key: 83B99EDB1151390B")
        );

        let sig_str = base64_to_string(sig_b64).expect("sig base64 decode should succeed");
        let sig = minisign_verify::Signature::decode(&sig_str).expect("sig decode should succeed");
        assert_eq!(
            sig.trusted_comment(),
            "timestamp:1791002018\tfile:miniserve-gui_v0.8.2_portable_x64.zip"
        );
    }

    #[test]
    fn test_select_update_from_manifest() {
        let manifest_with_platform = serde_json::json!({
            "version": "v0.9.0",
            "notes": "release notes",
            "pub_date": "2026-12-25T00:00:00Z",
            "platforms": {
                "windows-x86_64": {
                    "url": "https://example.com/setup.exe",
                    "signature": "sig-win"
                }
            }
        });

        let selected = select_update_from_manifest(
            manifest_with_platform.clone(),
            "0.8.7",
            PackageType::Installer,
            "windows-x86_64",
        )
        .unwrap()
        .expect("matching platform should return update");
        assert_eq!(selected.version, "0.9.0");
        assert_eq!(selected.notes, "release notes");
        assert_eq!(selected.pub_date, "2026-12-25T00:00:00Z");
        assert_eq!(selected.url, "https://example.com/setup.exe");
        assert_eq!(selected.signature, "sig-win");
        assert_eq!(selected.platform_key, "windows-x86_64");

        // 同版本返回 None
        let same_ver = select_update_from_manifest(
            manifest_with_platform.clone(),
            "0.9.0",
            PackageType::Installer,
            "windows-x86_64",
        )
        .unwrap();
        assert!(same_ver.is_none());

        // 非 DEB 缺少平台返回 None
        let missing_non_deb = select_update_from_manifest(
            manifest_with_platform.clone(),
            "0.8.7",
            PackageType::AppImage,
            "linux-x86_64",
        )
        .unwrap();
        assert!(missing_non_deb.is_none());

        // 非 DEB 空 URL 返回 None
        let empty_url_manifest = serde_json::json!({
            "version": "0.9.0",
            "platforms": {
                "linux-x86_64": {
                    "url": "   ",
                    "signature": "sig-linux"
                }
            }
        });
        let empty_url_non_deb = select_update_from_manifest(
            empty_url_manifest,
            "0.8.7",
            PackageType::AppImage,
            "linux-x86_64",
        )
        .unwrap();
        assert!(empty_url_non_deb.is_none());

        // DEB 缺少平台仍返回 Some（用于手动下载弹窗提示）
        let missing_deb = select_update_from_manifest(
            manifest_with_platform,
            "0.8.7",
            PackageType::Deb,
            "linux-x86_64",
        )
        .unwrap()
        .expect("deb without platform entry should still prompt");
        assert_eq!(missing_deb.version, "0.9.0");
        assert!(missing_deb.url.is_empty());
        assert!(missing_deb.signature.is_empty());
        assert_eq!(missing_deb.platform_key, "linux-x86_64");
    }
}

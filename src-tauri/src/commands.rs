use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use log::info;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::http::{fetch_url_with_fallback, get_effective_proxy, stream_response_to_file};
use crate::state::{AppState, EngineStatus, QrCodeResponse, ServerConfig, ServerStatus};
use crate::utils::{
    build_miniserve_args, get_config_path, get_engine_path, get_local_ips, is_portable,
    sanitize_path_history, validate_config,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

// ============ Shared Helpers ============

/// Run `miniserve --version` and return the raw version string (e.g. "miniserve 0.27.0").
fn get_engine_version(path: &std::path::Path) -> Option<String> {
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

/// 检查目标主机端口是否已监听（单次连接 300ms 超时）。
fn is_port_listening(host: &str, port: u16) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    addrs
        .filter_map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).ok())
        .next()
        .is_some()
}

// ============ Tauri Commands ============

#[tauri::command]
pub async fn get_engine_status(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    let path = get_engine_path();
    let exists = path.exists();
    let version = if exists {
        // 命中缓存则不再 spawn 子进程查询版本（锁在 await 前释放）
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
            // 只缓存成功读取到的版本，失败下次重试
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

#[tauri::command]
pub async fn download_engine(
    app_handle: AppHandle,
    state: State<'_, AppState>,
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

    // Fetch latest release with proxy fallback
    let response = fetch_url_with_fallback(api_url, effective_proxy.as_deref(), false, None).await?;
    if !response.status().is_success() {
        let err_text = response.text().await.unwrap_or_default();
        #[derive(Deserialize, Debug)]
        struct GithubError { message: String }
        let msg = serde_json::from_str::<GithubError>(&err_text)
            .map(|e| e.message)
            .unwrap_or(err_text);
        return Err(format!("获取版本失败: {}", msg));
    }

    let release: Release = response.json().await.map_err(|e| e.to_string())?;

    // Check if already up to date
    let dest_path = get_engine_path();
    if let Some(current_ver) = dest_path.exists().then(|| get_engine_version(&dest_path)).flatten() {
        let current_num = current_ver.replace("miniserve ", "");
        let latest_ver = release.tag_name.trim_start_matches('v');
        if current_num == latest_ver {
            return Ok(format!("已是最新版本 (v{})", latest_ver));
        }
    }

    // Find matching asset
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

    // Download binary with proxy fallback
    let response = fetch_url_with_fallback(
        &asset.browser_download_url,
        effective_proxy.as_deref(),
        true,
        Some(std::time::Duration::from_secs(30)),
    ).await?;

    let bin_dir = get_engine_path().parent().unwrap().to_path_buf();
    fs::create_dir_all(&bin_dir).map_err(|e| e.to_string())?;

    let tmp_path = bin_dir.join("miniserve.tmp");
    let file = File::create(&tmp_path).map_err(|e| e.to_string())?;

    let mut last_emit = std::time::Instant::now();
    let mut last_pct = 0.0;
    let app_handle_download = app_handle.clone();

    stream_response_to_file(response, file, move |_chunk, downloaded, total_size| {
        let pct = if total_size > 0 {
            (downloaded as f64 / total_size as f64) * 100.0
        } else {
            0.0
        };
        if last_emit.elapsed().as_millis() >= 80 || (pct - last_pct).abs() >= 1.0 || (total_size > 0 && downloaded == total_size) {
            last_emit = std::time::Instant::now();
            last_pct = pct;
            let _ = app_handle_download.emit("download-progress", pct);
        }
    }).await?;

    fs::rename(&tmp_path, &dest_path).map_err(|e| e.to_string())?;

    // 引擎已更新，清除版本缓存供下次查询
    if let Ok(mut cache) = state.engine_version_cache.lock() {
        *cache = None;
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dest_path).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dest_path, perms).map_err(|e| e.to_string())?;
    }

    info!("Engine downloaded to {} (tag: {})", dest_path.display(), release.tag_name);
    Ok(format!("{} (v{})", dest_path.to_string_lossy(), release.tag_name))
}

fn load_config_from_path(path: &std::path::Path) -> Result<ServerConfig, String> {
    if !path.exists() {
        return Ok(ServerConfig::default());
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut cfg: ServerConfig = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    cfg.path_history = sanitize_path_history(&cfg.path_history);
    Ok(cfg)
}

fn save_config_to_path(path: &std::path::Path, mut config: ServerConfig) -> Result<(), String> {
    config.path_history = sanitize_path_history(&config.path_history);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn load_config() -> Result<ServerConfig, String> {
    let path = get_config_path();
    load_config_from_path(&path)
}

#[tauri::command]
pub async fn save_config(config: ServerConfig) -> Result<(), String> {
    let path = get_config_path();
    save_config_to_path(&path, config)?;
    info!("Config saved to {}", path.display());
    Ok(())
}

#[tauri::command]
pub async fn start_server(
    config: ServerConfig,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<ServerStatus, String> {
    // 防止并发启动
    if state.starting.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err("服务正在启动中，请稍候".into());
    }

    // 使用 drop guard 确保 starting 标志在函数退出时重置
    struct StartingGuard<'a>(&'a AtomicBool);
    impl Drop for StartingGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _guard = StartingGuard(&state.starting);

    // 验证配置
    validate_config(&config)?;

    // Kill existing process and clean up job object
    state.kill_child()?;

    let engine_path = get_engine_path();
    if !engine_path.exists() {
        return Err("引擎未安装，请先下载".into());
    }

    let args = build_miniserve_args(&config)?;
    info!("Starting miniserve with args: {:?}", args);

    let mut child = Command::new(&engine_path);
    child
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = child.spawn().map_err(|e| e.to_string())?;

    // Windows: Create Job Object and assign child process
    // This ensures child processes are killed when parent exits unexpectedly
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        let job = crate::job_object::create_kill_on_close_job()?;
        let process_handle = child.as_raw_handle();
        crate::job_object::assign_process_to_job(job, process_handle as *mut _)?;
        if let Ok(mut job_guard) = state.job_handle.lock() {
            *job_guard = Some(job);
        }
        log::info!("Child process assigned to job object (kill-on-close)");
    }

    // Read stdout and stderr output
    let stdout = child.stdout.take().map(|s| BufReader::new(s));
    let stderr = child.stderr.take().map(|s| BufReader::new(s));

    // For capturing random route and start signal (explicit listening URL) from stdout
    let (tx_route, rx_route) = std::sync::mpsc::channel();
    let (tx_started, rx_started) = std::sync::mpsc::channel();

    // 日志合批：reader 线程只投递到 channel，由聚合线程每 100ms 批量 emit 一次，
    // 避免 miniserve (-v) 高流量访问时逐行 IPC 事件拖慢前端
    let (tx_log, rx_log) = std::sync::mpsc::channel::<String>();
    let tx_log_stderr = tx_log.clone();

    // Log stdout in background and capture random route / startup signal, send to aggregator
    let engine_path_for_log = engine_path.clone();
    let args_for_log = args.clone();
    let capture_route = config.random_route;
    let target_port = config.port;
    thread::spawn(move || {
        if let Some(stdout) = stdout {
            for line in stdout.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                log::info!("{}", trimmed);
                let _ = tx_log.send(trimmed.to_string());
                // Miniserve outputs lines starting with "http://" or "https://" when it successfully starts listening.
                // Examples: "http://127.0.0.1:8080" or "http://192.168.1.5:8080/random_path"
                if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    let _ = tx_started.send(());
                    if capture_route {
                        // Extract path part after port
                        let port_str = format!(":{}", target_port);
                        if let Some(port_pos) = trimmed.find(&port_str) {
                            let path_part = trimmed[port_pos + port_str.len()..].trim_end_matches('/');
                            if !path_part.is_empty() {
                                let _ = tx_route.send(path_part.to_string());
                            }
                        }
                    }
                }
            }
        }
    });

    // Log stderr in background, send to aggregator
    thread::spawn(move || {
        if let Some(stderr) = stderr {
            for line in stderr.lines().map_while(Result::ok) {
                log::warn!("{}", line);
                let _ = tx_log_stderr.send(line.trim().to_string());
            }
        }
    });

    // Aggregator: batch log lines, emit every 100ms; exits when both readers finish
    let app_handle_logs = app_handle.clone();
    thread::spawn(move || {
        const FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);
        loop {
            match rx_log.recv_timeout(FLUSH_INTERVAL) {
                Ok(first) => {
                    let mut batch = vec![first];
                    while let Ok(line) = rx_log.try_recv() {
                        batch.push(line);
                    }
                    let _ = app_handle_logs.emit("server-log", &batch);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    // Poll for process readiness without blocking for a full fixed duration.
    // Retain a safe maximum timeout (up to 1500ms for random route, 1000ms for standard)
    // to allow miniserve sufficient time under high CPU load or complex routes,
    // while returning immediately once the listening signal is received.
    let start_time = std::time::Instant::now();
    let max_wait = if config.random_route {
        std::time::Duration::from_millis(1500)
    } else {
        std::time::Duration::from_millis(1000)
    };

    let mut random_route = None;
    let mut started = false;
    while start_time.elapsed() < max_wait {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            let cmd_str = std::iter::once(engine_path_for_log.to_string_lossy().to_string())
                .chain(args_for_log)
                .collect::<Vec<_>>()
                .join(" ");
            return Err(format!(
                "miniserve 启动失败 (exit code: {:?})\n命令: {}\n请查看日志获取详细信息",
                status.code(),
                cmd_str
            ));
        }

        if config.random_route {
            if let Ok(route) = rx_route.try_recv() {
                log::info!("[debug] received route: {:?}", route);
                random_route = Some(route);
                started = true;
                break;
            }
        } else if rx_started.try_recv().is_ok() {
            started = true;
            break;
        }

        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
        let cmd_str = std::iter::once(engine_path_for_log.to_string_lossy().to_string())
            .chain(args_for_log)
            .collect::<Vec<_>>()
            .join(" ");
        return Err(format!(
            "miniserve 启动失败 (exit code: {:?})\n命令: {}\n请查看日志获取详细信息",
            status.code(),
            cmd_str
        ));
    }

    if config.random_route && random_route.is_none() {
        if let Ok(route) = rx_route.try_recv() {
            random_route = Some(route);
        } else {
            return Err("miniserve 启动超时：未能获取随机路由地址，请检查服务日志".to_string());
        }
    } else if !started && rx_started.try_recv().is_err() {
        // Fallback: 进程存活但未解析到监听 URL，实际探测端口确认是否真的在监听，
        // 避免在服务未就绪时误报“运行中”。
        let probe_hosts: Vec<&str> = match config.interfaces.as_str() {
            "0.0.0.0" | "::" | "localhost" => vec!["127.0.0.1", "::1"],
            "127.0.0.1" | "::1" => vec![config.interfaces.as_str()],
            s if s.contains(':') => vec![s.trim_start_matches('[').trim_end_matches(']')],
            s => vec![s],
        };
        let port_open = probe_hosts.iter().any(|h| is_port_listening(h, config.port));
        if !port_open {
            return Err("miniserve 启动超时：未能确认端口已监听，请查看服务日志后重试".to_string());
        }
        log::warn!("miniserve 未在预期时间内输出监听 URL，但端口已确认监听，继续");
    }

    let pid = child.id();

    // 生成所有可访问的 URL
    let route_suffix = random_route.clone().unwrap_or_default();
    log::info!("[debug] final route_suffix: {}", route_suffix);
    let urls: Vec<String> = if config.interfaces == "0.0.0.0" || config.interfaces == "::" {
        let ips = get_local_ips();
        if ips.is_empty() {
            vec![format!("http://127.0.0.1:{}{}", config.port, route_suffix)]
        } else {
            ips.iter().map(|ip| format!("http://{}:{}{}", ip, config.port, route_suffix)).collect()
        }
    } else if config.interfaces.contains(':') && !config.interfaces.starts_with('[') {
        // Specific IPv6 address
        vec![format!("http://[{}]:{}{}", config.interfaces, config.port, route_suffix)]
    } else {
        // Specific IPv4 address
        vec![format!("http://{}:{}{}", config.interfaces, config.port, route_suffix)]
    };

    let url = urls.first().cloned();

    {
        let mut child_guard = state.child.lock().map_err(|e| e.to_string())?;
        *child_guard = Some(child);
    }
    {
        let mut url_guard = state.server_url.lock().map_err(|e| e.to_string())?;
        *url_guard = url.clone();
    }

    let _ = app_handle.emit("server-started", &urls);

    Ok(ServerStatus {
        running: true,
        pid: Some(pid),
        url,
        urls,
        port: Some(config.port),
    })
}

#[tauri::command]
pub async fn stop_server(state: State<'_, AppState>, app_handle: AppHandle) -> Result<(), String> {
    state.kill_child()?;
    {
        let mut url_guard = state.server_url.lock().map_err(|e| e.to_string())?;
        *url_guard = None;
    }
    let _ = app_handle.emit("server-stopped", ());
    Ok(())
}

#[tauri::command]
pub async fn get_server_status(state: State<'_, AppState>) -> Result<ServerStatus, String> {
    let child_guard = state.child.lock().map_err(|e| e.to_string())?;
    let url_guard = state.server_url.lock().map_err(|e| e.to_string())?;

    let running = child_guard.is_some();
    let pid = child_guard.as_ref().map(|c| c.id());
    let url = url_guard.clone();
    let urls: Vec<String> = url.iter().cloned().collect();

    Ok(ServerStatus {
        running,
        pid,
        url,
        urls,
        port: None,
    })
}

// async：QR/PNG 编码是 CPU 密集操作，避免同步命令阻塞主线程
#[tauri::command(async)]
pub fn generate_qr(data: String) -> Result<QrCodeResponse, String> {
    use qrcode::QrCode;
    use image::Luma;

    let code = QrCode::new(data.as_bytes()).map_err(|e| e.to_string())?;
    let image = code.render::<Luma<u8>>().build();

    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    let base64_data =
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &buf);

    Ok(QrCodeResponse {
        data: format!("data:image/png;base64,{}", base64_data),
    })
}

#[tauri::command]
pub fn get_autostart_status() -> Result<bool, String> {
    crate::autostart::is_enabled()
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<bool, String> {
    if enabled {
        crate::autostart::enable()?;
    } else {
        crate::autostart::disable()?;
    }
    crate::autostart::is_enabled()
}

#[tauri::command]
pub fn get_startup_mode() -> bool {
    std::env::args().any(|arg| arg == crate::autostart::AUTOSTART_ARG)
}

#[tauri::command]
pub fn get_install_dir() -> Result<String, String> {
    let dir = std::env::current_exe()
        .and_then(|p| {
            p.parent()
                .map(|p| p.to_path_buf())
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "No parent dir"))
        })
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| e.to_string())?;

    // Return the original long path directly without short path conversion
    // NSIS /D= parameter supports long paths with spaces
    Ok(dir)
}

#[derive(Serialize)]
pub struct UpdaterConfig {
    pub endpoints: Vec<String>,
    pub proxy: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct UpdaterPluginConfig {
    pub endpoints: Vec<String>,
    #[serde(default)]
    pub proxy: Option<String>,
}

/// 获取更新器公钥（来自 tauri.conf.json plugins.updater.pubkey）
fn get_updater_pubkey(app_handle: &AppHandle) -> Result<String, String> {
    let plugins = &app_handle.config().plugins.0;
    let updater_value = plugins.get("updater").ok_or("updater config not found")?;
    updater_value
        .get("pubkey")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or("updater pubkey not found in config".into())
}

/// 将 base64 编码的 minisign 文本解码为明文字符串；若已经是明文（以 untrusted comment 开头）则原样返回
fn base64_to_string(s: &str) -> Result<String, String> {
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

/// 验证下载文件的 minisign 签名
fn verify_signature(data: &[u8], signature_b64: &str, pubkey_b64: &str) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};
    let pubkey_str = base64_to_string(pubkey_b64)
        .map_err(|e| format!("PUBKEY_PARSE_FAILED:{}", e))?;
    let public_key = PublicKey::decode(&pubkey_str)
        .map_err(|e| format!("PUBKEY_PARSE_FAILED:{}", e))?;

    let sig_str = base64_to_string(signature_b64)
        .map_err(|e| format!("SIGNATURE_PARSE_FAILED:{}", e))?;
    let signature = Signature::decode(&sig_str)
        .map_err(|e| format!("SIGNATURE_PARSE_FAILED:{}", e))?;

    public_key
        .verify(data, &signature, true)
        .map_err(|_| "SIGNATURE_INVALID".into())
}

/// 以 root 权限替换 AppImage。shell 片段是固定字符串，路径只通过 argv 传入，
/// 避免拼接用户可控路径，也不在 /tmp 落可被替换的脚本文件。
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
            "set -e; rm -f -- \"$1\"; cp -- \"$2\" \"$3\"",
            "miniserve-gui-update",
            target_path,
            source_path,
            final_path,
        ])
        .output()
        .map_err(|e| format!("PKEXEC_FAILED:{}", e))
}

#[tauri::command]
pub fn get_updater_config(app_handle: AppHandle) -> Result<UpdaterConfig, String> {
    let plugins = &app_handle.config().plugins.0;
    let updater_value = plugins.get("updater").ok_or("updater config not found")?;
    let config: UpdaterPluginConfig = serde_json::from_value(updater_value.clone())
        .map_err(|e| format!("failed to parse updater config: {}", e))?;

    let effective_proxy = get_effective_proxy().or(config.proxy);

    Ok(UpdaterConfig {
        endpoints: config.endpoints,
        proxy: effective_proxy,
    })
}

/// Fetch update manifest with proxy fallback (moved from frontend to avoid CSP issues).
#[tauri::command]
pub async fn fetch_update_manifest(
    _app_handle: AppHandle,
    url: String,
) -> Result<serde_json::Value, String> {
    let effective_proxy = get_effective_proxy();
    let response = fetch_url_with_fallback(&url, effective_proxy.as_deref(), false, None).await?;
    if !response.status().is_success() {
        return Err(format!("MANIFEST_FETCH_FAILED:{}", response.status()));
    }
    response.json().await.map_err(|e| format!("MANIFEST_PARSE_FAILED:{}", e))
}

#[tauri::command]
pub async fn download_and_install_update(
    app_handle: AppHandle,
    url: String,
    signature: String,
    version: String,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        // 如果当前不是 AppImage 环境，说明是通过 deb 或其他方式安装的
        // 直接返回错误，让前端引导用户去 Release 页面下载
        if std::env::var("APPIMAGE").is_err() {
            return Err("NON_PORTABLE_INSTALL".into());
        }
    }

    // 便携版需覆盖 exe，提前确认目录可写，避免下载完成后才失败
    #[cfg(windows)]
    if is_portable() {
        crate::portable_updater::ensure_exe_dir_writable()?;
    }

    info!("开始下载更新 v{}: {}", version, url);
    let effective_proxy = get_effective_proxy();

    info!("下载更新: {}", url);
    let response = fetch_url_with_fallback(
        &url,
        effective_proxy.as_deref(),
        true,
        Some(std::time::Duration::from_secs(30)),
    ).await?;

    if !response.status().is_success() {
        return Err(format!("DOWNLOAD_FAILED:HTTP {}", response.status()));
    }

    // 使用随机临时文件名直接流式写入，防止大文件占用过多内存和符号链接攻击
    let ext = std::path::Path::new(url.split('/').last().unwrap_or("update"))
        .extension()
        .unwrap_or(std::ffi::OsStr::new("exe"));
    let temp_file = tempfile::Builder::new()
        .prefix("miniserve-update-")
        .suffix(&format!(".{}", ext.to_string_lossy()))
        .tempfile_in(std::env::temp_dir())
        .map_err(|e| format!("TEMP_FILE_FAILED:{}", e))?;

    // Stream download directly to temp file with per-chunk timeout and throttled progress events
    let file = temp_file.reopen().map_err(|e| format!("TEMP_FILE_OPEN_FAILED:{}", e))?;
    let mut last_emit = std::time::Instant::now();
    let mut last_pct = 0.0;
    let app_handle_download = app_handle.clone();

    stream_response_to_file(response, file, move |_chunk, downloaded, total_size| {
        let pct = if total_size > 0 {
            (downloaded as f64 / total_size as f64) * 100.0
        } else {
            0.0
        };
        if last_emit.elapsed().as_millis() >= 80 || (pct - last_pct).abs() >= 1.0 || (total_size > 0 && downloaded == total_size) {
            last_emit = std::time::Instant::now();
            last_pct = pct;
            let _ = app_handle_download.emit("update-download-progress", serde_json::json!({
                "downloaded": downloaded,
                "total": total_size,
            }));
        }
    }).await?;

    // Verify signature
    if !signature.is_empty() {
        match get_updater_pubkey(&app_handle) {
            Ok(pubkey) => {
                let file_bytes = fs::read(temp_file.path()).map_err(|e| format!("READ_TEMP_FAILED:{}", e))?;
                verify_signature(&file_bytes, &signature, &pubkey)?;
                info!("签名验证通过");
            }
            Err(e) => {
                return Err(format!("PUBKEY_NOT_FOUND:{}", e));
            }
        }
    } else {
        return Err("SIGNATURE_MISSING".into());
    }

    let temp_path = temp_file.into_temp_path();
    info!("更新已下载到: {:?}", temp_path);

    #[cfg(windows)]
    {
        use std::process::Command;

        // 便携版：用 zip 覆盖 + helper 进程原子替换 exe
        if is_portable() {
            let staged = crate::portable_updater::stage_archive(&temp_path)?;
            return crate::portable_updater::apply_staged(&staged, &app_handle);
        }

        let install_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));

        let mut cmd = Command::new(&temp_path);
        cmd.arg("/S").arg("/R");
        if let Some(dir) = install_dir {
            cmd.arg(format!("/D={}", dir.display()));
        }

        cmd.spawn().map_err(|e| format!("INSTALLER_LAUNCH_FAILED:{}", e))?;
        info!("安装程序已启动，正在退出当前进程以释放文件锁");
        app_handle.exit(0);
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;

        let source_path = temp_path.to_string_lossy().to_string();

        let (output, relaunch_path) = if source_path.ends_with(".deb") {
            info!("检测到 deb 文件，使用 dpkg 安装...");
            // 直接传参给 pkexec，不经过 sh -c，避免 shell 注入
            let output = std::process::Command::new("pkexec")
                .args(["dpkg", "-i", &source_path])
                .output()
                .map_err(|e| format!("PKEXEC_FAILED:{}", e))?;
            (output, None)
        } else {
            info!("执行 AppImage/二进制文件 替换...");
            // 设置可执行权限
            let mut perms = fs::metadata(&temp_path).map_err(|e| e.to_string())?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&temp_path, perms).map_err(|e| e.to_string())?;

            // 获取真实目标路径：如果是 AppImage 运行，必须通过环境变量获取真正的外部文件路径
            let target_path = if let Ok(appimage_path) = std::env::var("APPIMAGE") {
                appimage_path
            } else {
                std::env::current_exe().map_err(|e| e.to_string())?.to_string_lossy().to_string()
            };

            let target_path_buf = std::path::PathBuf::from(&target_path);
            let target_dir = target_path_buf.parent().unwrap();
            // 使用 Path::file_name() 提取文件名，防止路径穿越
            let raw_name = url
                .split('/')
                .last()
                .filter(|name| name.ends_with(".AppImage"))
                .ok_or("APPIMAGE_URL_PARSE_FAILED")?;
            let final_name = std::path::Path::new(raw_name)
                .file_name()
                .ok_or("APPIMAGE_NAME_INVALID")?;
            let final_path = target_dir.join(final_name).to_string_lossy().to_string();

            let output = run_pkexec_appimage_replace(&target_path, &source_path, &final_path)?;
            (output, Some(final_path))
        };

        if output.status.success() {
            info!("更新安装成功，重启应用");
            if let Some(path) = relaunch_path {
                if let Err(e) = crate::autostart::sync_for_path(std::path::Path::new(&path)) {
                    log::warn!("更新后同步开机自启路径失败: {}", e);
                }
                std::process::Command::new(&path)
                    .spawn()
                    .map_err(|e| format!("APPIMAGE_RELAUNCH_FAILED:{}", e))?;
                app_handle.exit(0);
            } else {
                app_handle.restart();
            }
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            log::error!("pkexec 失败: {}", stderr);
            return Err(format!("INSTALL_FAILED:{}", stderr.trim()));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;

        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let target_path = current_exe.to_string_lossy().to_string();

        // macOS: 替换并重启
        fs::copy(&temp_path, &target_path).map_err(|e| format!("REPLACE_FAILED:{}", e))?;

        // 设置可执行权限
        Command::new("chmod")
            .args(["+x", &target_path])
            .status()
            .ok();

        info!("更新安装成功，重启应用");
        app_handle.restart();
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    Ok(())
}

#[tauri::command]
pub fn get_package_type() -> String {
    #[cfg(target_os = "linux")]
    {
        if std::env::var("APPIMAGE").is_ok() {
            return "appimage".to_string();
        }
        // Linux 下如果不是 AppImage，默认视为 deb/已安装版本
        return "deb".to_string();
    }

    #[cfg(target_os = "windows")]
    {
        if crate::utils::is_portable() {
            return "portable".to_string();
        }
        return "installer".to_string();
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    "unknown".to_string()
}

#[tauri::command]
pub fn show_window_command(app_handle: AppHandle) -> Result<(), String> {
    crate::show_window(&app_handle);
    Ok(())
}

#[tauri::command]
pub fn update_tray_menu(
    tray_state: State<'_, crate::TrayMenuState>,
    show_text: String,
    quit_text: String,
) -> Result<(), String> {
    tray_state.show_item.set_text(show_text).map_err(|e| e.to_string())?;
    tray_state.quit_item.set_text(quit_text).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

#[test]
    fn test_config_deserialization() {
        let old_json = r#"{
            "path": "",
            "port": 8080,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "github_proxy": "https://example.com/"
        }"#;
        let cfg: ServerConfig = serde_json::from_str(old_json).unwrap();
        assert_eq!(cfg.proxy, "");
        assert!(cfg.path_history.is_empty());

        let new_json = r#"{
            "path": "",
            "port": 8080,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "proxy": "127.0.0.1:7897"
        }"#;
        let cfg2: ServerConfig = serde_json::from_str(new_json).unwrap();
        assert_eq!(cfg2.proxy, "127.0.0.1:7897");
        assert!(cfg2.path_history.is_empty());
    }

    #[test]
    fn test_load_and_save_config_sanitizes_path_history() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");

        // 旧配置无 path_history 时保持默认空数组（不做反向迁移）
        let old_json = r#"{
            "path": "D:\\ExistingShare\\",
            "port": 8080,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false
        }"#;
        fs::write(&config_path, old_json).unwrap();
        let loaded_old = load_config_from_path(&config_path).unwrap();
        assert_eq!(loaded_old.path, "D:\\ExistingShare\\");
        assert!(loaded_old.path_history.is_empty());

        // save_config 写入前清洗去重并截断
        let cfg = ServerConfig {
            path_history: vec![
                "".to_string(),
                "  D:\\Share\\A\\  ".to_string(),
                "D:\\Share\\A".to_string(),
                "D:\\Share\\B\\".to_string(),
                "C:\\bad\npath".to_string(),
            ],
            ..ServerConfig::default()
        };
        save_config_to_path(&config_path, cfg).unwrap();

        let saved_raw = fs::read_to_string(&config_path).unwrap();
        let saved_parsed: ServerConfig = serde_json::from_str(&saved_raw).unwrap();
        assert_eq!(
            saved_parsed.path_history,
            vec!["D:\\Share\\A".to_string(), "D:\\Share\\B".to_string()]
        );

        // load_config 加载脏数据时同样兜底清洗
        let dirty_json = serde_json::json!({
            "path": "",
            "port": 8080,
            "interfaces": "0.0.0.0",
            "auth_username": null,
            "auth_password": null,
            "upload": false,
            "mkdir": false,
            "color_scheme": "squirrel",
            "title": "miniserve",
            "compress": "",
            "hidden": false,
            "path_history": (1..=12).map(|i| format!("D:\\Hist\\p{}\\", i)).collect::<Vec<_>>()
        });
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&dirty_json).unwrap(),
        )
        .unwrap();
        let loaded_dirty = load_config_from_path(&config_path).unwrap();
        assert_eq!(
            loaded_dirty.path_history.len(),
            crate::utils::MAX_PATH_HISTORY
        );
        assert_eq!(loaded_dirty.path_history[0], "D:\\Hist\\p1");
        assert_eq!(loaded_dirty.path_history[9], "D:\\Hist\\p10");
    }

    #[test]
    fn test_pubkey_and_signature_decoding() {
        let pubkey_b64 = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDgzQjk5RURCMTE1MTM5MEIKUldRTE9WRVIyNTY1Z3pVZWRIQzh1bythRWZ3bWJsdTdoeS9uUTEvL0ZBa3I1bXZEd1o3cWpRbTYK";
        let sig_b64 = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRTE9WRVIyNTY1Z3c5d1VUZ2txLzY4QVVoR1lWK0YvYitaeEJnazArSDNHUkJrVmdPVzcxb0xpZ1gySEJvTEJvNG5BbEdmQmFqMHVnRVF0dmZLNEFNaTRKZ0tUclo1RFE0PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzkxMDAyMDE4CWZpbGU6bWluaXNlcnZlLWd1aV92MC44LjJfcG9ydGFibGVfeDY0LnppcApWSW0xSDJMUVlIY2pZVEZRR2NFbWxERkpSMEtIeWMxall6NEh1U2Q0UUdpR2I2UUx1ajNXNzJvQXk2bjRlTUQ2ZGNLdk9wak96UDV1R1BMS1pFY2ZBdz09Cg==";

        let pubkey_str = base64_to_string(pubkey_b64).expect("pubkey base64 decode should succeed");
        let pubkey = minisign_verify::PublicKey::decode(&pubkey_str).expect("pubkey decode should succeed");
        assert_eq!(pubkey.untrusted_comment(), Some("untrusted comment: minisign public key: 83B99EDB1151390B"));

        let sig_str = base64_to_string(sig_b64).expect("sig base64 decode should succeed");
        let sig = minisign_verify::Signature::decode(&sig_str).expect("sig decode should succeed");
        assert_eq!(sig.trusted_comment(), "timestamp:1791002018\tfile:miniserve-gui_v0.8.2_portable_x64.zip");
    }
}

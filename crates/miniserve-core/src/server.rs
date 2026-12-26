use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use log::info;

use crate::config::ServerConfig;
use crate::state::{AppEvent, AppState, EventSender, ServerStatus};
use crate::utils::{
    build_miniserve_args, build_miniserve_auth_env, get_engine_path, get_local_ips,
    redact_miniserve_args, validate_config,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// 检查目标主机端口是否已监听（单次连接 300ms 超时）。
fn is_port_listening(host: &str, port: u16) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};

    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    addrs
        .filter_map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).ok())
        .next()
        .is_some()
}

fn is_port_busy_error(err: &std::io::Error) -> bool {
    use std::io::ErrorKind;
    #[cfg(windows)]
    {
        matches!(
            err.kind(),
            ErrorKind::AddrInUse | ErrorKind::PermissionDenied
        )
    }
    #[cfg(not(windows))]
    {
        err.kind() == ErrorKind::AddrInUse
    }
}

fn try_bind_available(addr: std::net::SocketAddr, port: u16) -> Result<bool, String> {
    match std::net::TcpListener::bind(addr) {
        Ok(listener) => {
            drop(listener);
            Ok(true)
        }
        Err(e) if is_port_busy_error(&e) => {
            Err(format!("端口 {} 已被占用，请更换端口或停止占用进程", port))
        }
        Err(_) => Ok(false),
    }
}

fn check_port_available(interfaces: &str, port: u16) -> Result<(), String> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

    match interfaces {
        "::" | "localhost" => {
            for addr in [
                SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
                SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port),
                SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), port),
            ] {
                try_bind_available(addr, port)?;
            }
            Ok(())
        }
        "0.0.0.0" => {
            for addr in [
                SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
                SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
            ] {
                try_bind_available(addr, port)?;
            }
            Ok(())
        }
        raw => {
            let trimmed = raw.trim_start_matches('[').trim_end_matches(']');
            let Ok(ip) = trimmed.parse::<IpAddr>() else {
                return Ok(());
            };
            try_bind_available(SocketAddr::new(ip, port), port)?;
            let wildcard = match ip {
                IpAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
                IpAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), port),
            };
            if let Err(busy_msg) = try_bind_available(wildcard, port) {
                if is_port_listening(&ip.to_string(), port) {
                    return Err(busy_msg);
                }
            }
            Ok(())
        }
    }
}

fn format_start_failure_message(
    engine_path: &Path,
    args: &[String],
    exit_code: Option<i32>,
) -> String {
    let cmd_str = std::iter::once(engine_path.to_string_lossy().to_string())
        .chain(redact_miniserve_args(args))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "miniserve 启动失败 (exit code: {:?})\n命令: {}\n请查看日志获取详细信息",
        exit_code, cmd_str
    )
}

pub async fn start_server(
    config: ServerConfig,
    state: &AppState,
    events: Option<EventSender>,
) -> Result<ServerStatus, String> {
    if state
        .starting
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("服务正在启动中，请稍候".into());
    }

    struct StartingGuard<'a>(&'a AtomicBool);
    impl Drop for StartingGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _guard = StartingGuard(&state.starting);

    validate_config(&config)?;
    state.kill_child()?;

    let engine_path = get_engine_path();
    if !engine_path.exists() {
        return Err("引擎未安装，请先下载".into());
    }

    check_port_available(&config.interfaces, config.port)?;

    let args = build_miniserve_args(&config)?;
    let auth_env = build_miniserve_auth_env(&config);
    let safe_args = redact_miniserve_args(&args);
    info!(
        "Starting miniserve with args: {:?} (auth={})",
        safe_args,
        auth_env.is_some()
    );

    let mut child = Command::new(&engine_path);
    child
        .args(&args)
        .env_remove("MINISERVE_AUTH")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(ref auth) = auth_env {
        child.env("MINISERVE_AUTH", auth);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(CREATE_NO_WINDOW);
    }

    let child = child.spawn().map_err(|e| e.to_string())?;

    // 在 child 移交给 state.child 之前，若提前返回 Err，确保终止并回收子进程，避免泄漏孤儿进程。
    struct ChildGuard<'a> {
        child: Option<std::process::Child>,
        #[cfg_attr(not(windows), allow(dead_code))]
        state: &'a AppState,
    }
    impl Drop for ChildGuard<'_> {
        fn drop(&mut self) {
            if let Some(mut c) = self.child.take() {
                let _ = c.kill();
                let _ = c.wait();
                #[cfg(windows)]
                {
                    if let Ok(mut job_guard) = self.state.job_handle.lock() {
                        if let Some(job) = job_guard.take() {
                            unsafe {
                                crate::job_object::close_job(job);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut child_guard = ChildGuard {
        child: Some(child),
        state,
    };

    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        let job = crate::job_object::create_kill_on_close_job()?;
        let process_handle = child_guard.child.as_ref().unwrap().as_raw_handle();
        if let Err(e) = unsafe { crate::job_object::assign_process_to_job(job, process_handle) } {
            unsafe {
                crate::job_object::close_job(job);
            }
            return Err(e);
        }
        if let Ok(mut job_guard) = state.job_handle.lock() {
            *job_guard = Some(job);
        }
        log::info!("Child process assigned to job object (kill-on-close)");
    }

    let stdout = child_guard
        .child
        .as_mut()
        .unwrap()
        .stdout
        .take()
        .map(BufReader::new);
    let stderr = child_guard
        .child
        .as_mut()
        .unwrap()
        .stderr
        .take()
        .map(BufReader::new);

    let (tx_route, rx_route) = std::sync::mpsc::channel();
    let (tx_started, rx_started) = std::sync::mpsc::channel();

    let (tx_log, rx_log) = std::sync::mpsc::channel::<String>();
    let tx_log_stderr = tx_log.clone();

    let engine_path_for_log = engine_path.clone();
    let args_for_log = args.clone();
    let capture_route = config.random_route;
    let target_port = config.port;
    let registered_pid = Arc::new(AtomicU32::new(0));
    let registered_pid_for_stdout = registered_pid.clone();
    let events_for_exit = events.clone();
    thread::spawn(move || {
        if let Some(stdout) = stdout {
            for line in stdout.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                log::info!("{}", trimmed);
                let _ = tx_log.send(trimmed.to_string());
                if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    let _ = tx_started.send(());
                    if capture_route {
                        let port_str = format!(":{}", target_port);
                        if let Some(port_pos) = trimmed.find(&port_str) {
                            let path_part =
                                trimmed[port_pos + port_str.len()..].trim_end_matches('/');
                            if !path_part.is_empty() {
                                let _ = tx_route.send(path_part.to_string());
                            }
                        }
                    }
                }
            }
        }
        // stdout EOF 表示子进程已退出或关闭管道；仅在启动完成且已登记 PID 后通知 UI
        let pid = registered_pid_for_stdout.load(Ordering::SeqCst);
        if pid != 0 {
            if let Some(ref tx) = events_for_exit {
                let _ = tx.send(AppEvent::ServerProcessEnded(pid));
            }
        }
    });

    thread::spawn(move || {
        if let Some(stderr) = stderr {
            for line in stderr.lines().map_while(Result::ok) {
                log::warn!("{}", line);
                let _ = tx_log_stderr.send(line.trim().to_string());
            }
        }
    });

    let events_for_logs = events.clone();
    thread::spawn(move || {
        const FLUSH_INTERVAL: Duration = Duration::from_millis(100);
        loop {
            match rx_log.recv_timeout(FLUSH_INTERVAL) {
                Ok(first) => {
                    let mut batch = vec![first];
                    while let Ok(line) = rx_log.try_recv() {
                        batch.push(line);
                    }
                    if let Some(ref tx) = events_for_logs {
                        let _ = tx.send(AppEvent::ServerLogBatch(batch));
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let start_time = Instant::now();
    let max_wait = if config.random_route {
        Duration::from_millis(1500)
    } else {
        Duration::from_millis(1000)
    };

    let mut random_route = None;
    let mut started = false;
    while start_time.elapsed() < max_wait {
        if let Some(status) = child_guard
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .map_err(|e| e.to_string())?
        {
            return Err(format_start_failure_message(
                &engine_path_for_log,
                &args_for_log,
                status.code(),
            ));
        }

        if config.random_route {
            if let Ok(route) = rx_route.try_recv() {
                random_route = Some(route);
                started = true;
                break;
            }
        } else if rx_started.try_recv().is_ok() {
            started = true;
            break;
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    if let Some(status) = child_guard
        .child
        .as_mut()
        .unwrap()
        .try_wait()
        .map_err(|e| e.to_string())?
    {
        return Err(format_start_failure_message(
            &engine_path_for_log,
            &args_for_log,
            status.code(),
        ));
    }

    if config.random_route && random_route.is_none() {
        if let Ok(route) = rx_route.try_recv() {
            random_route = Some(route);
        } else {
            return Err("miniserve 启动超时：未能获取随机路由地址，请检查服务日志".to_string());
        }
    } else if !started && rx_started.try_recv().is_err() {
        let probe_hosts: Vec<&str> = match config.interfaces.as_str() {
            "0.0.0.0" | "::" | "localhost" => vec!["127.0.0.1", "::1"],
            "127.0.0.1" | "::1" => vec![config.interfaces.as_str()],
            s if s.contains(':') => vec![s.trim_start_matches('[').trim_end_matches(']')],
            s => vec![s],
        };
        let port_open = probe_hosts
            .iter()
            .any(|h| is_port_listening(h, config.port));
        if !port_open {
            return Err("miniserve 启动超时：未能确认端口已监听，请查看服务日志后重试".to_string());
        }
        log::warn!("miniserve 未在预期时间内输出监听 URL，但端口已确认监听，继续");
    }

    let pid = child_guard.child.as_ref().unwrap().id();
    let route_suffix = random_route.clone().unwrap_or_default();
    let urls: Vec<String> = if config.interfaces == "0.0.0.0" || config.interfaces == "::" {
        let ips = get_local_ips();
        if ips.is_empty() {
            vec![format!("http://127.0.0.1:{}{}", config.port, route_suffix)]
        } else {
            ips.iter()
                .map(|ip| format!("http://{}:{}{}", ip, config.port, route_suffix))
                .collect()
        }
    } else if config.interfaces.contains(':') && !config.interfaces.starts_with('[') {
        vec![format!(
            "http://[{}]:{}{}",
            config.interfaces, config.port, route_suffix
        )]
    } else {
        vec![format!(
            "http://{}:{}{}",
            config.interfaces, config.port, route_suffix
        )]
    };

    let url = urls.first().cloned();

    {
        let mut state_child = state.child.lock().map_err(|e| e.to_string())?;
        *state_child = child_guard.child.take();
    }
    registered_pid.store(pid, Ordering::SeqCst);
    {
        let mut url_guard = state.server_url.lock().map_err(|e| e.to_string())?;
        *url_guard = url.clone();
    }

    if let Some(ref tx) = events {
        let _ = tx.send(AppEvent::ServerStarted(urls.clone()));
    }

    Ok(ServerStatus {
        running: true,
        pid: Some(pid),
        url,
        urls,
        port: Some(config.port),
    })
}

pub fn stop_server(state: &AppState, events: Option<&EventSender>) -> Result<(), String> {
    state.kill_child()?;
    {
        let mut url_guard = state.server_url.lock().map_err(|e| e.to_string())?;
        *url_guard = None;
    }
    if let Some(tx) = events {
        let _ = tx.send(AppEvent::ServerStopped);
    }
    Ok(())
}

pub fn get_server_status(state: &AppState) -> Result<ServerStatus, String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_start_failure_message_redacts_password() {
        let args = vec![
            "/tmp/share".to_string(),
            "-p".to_string(),
            "8080".to_string(),
            "-a".to_string(),
            "alice:s3cr3t".to_string(),
        ];
        let msg = format_start_failure_message(Path::new("miniserve"), &args, Some(1));
        assert!(msg.contains("-a ***"));
        assert!(!msg.contains("s3cr3t"));
    }

    #[test]
    fn test_check_port_available_detects_occupied_loopback_port() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(check_port_available("127.0.0.1", port).is_err());
        assert!(check_port_available("0.0.0.0", port).is_err());
        assert!(check_port_available("::", port).is_err());

        drop(listener);
        assert!(check_port_available("127.0.0.1", port).is_ok());
    }

    #[test]
    fn test_check_port_available_detects_occupied_wildcard_port() {
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(check_port_available("0.0.0.0", port).is_err());
        assert!(check_port_available("::", port).is_err());
        assert!(check_port_available("127.0.0.1", port).is_err());

        drop(listener);
        assert!(check_port_available("0.0.0.0", port).is_ok());
    }
}

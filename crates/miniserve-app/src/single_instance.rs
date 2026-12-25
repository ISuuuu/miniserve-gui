use std::thread;

use single_instance::SingleInstance;

const LOCK_NAME: &str = "com.kim.miniserve-gui.single-instance";
#[cfg(windows)]
const PIPE_NAME: &str = r"\\.\pipe\com.kim.miniserve-gui.wake";

pub struct InstanceGuard {
    _guard: Option<SingleInstance>,
}

#[cfg_attr(not(unix), allow(dead_code))]
const MAX_WAKE_PAYLOAD_BYTES: usize = 1024;

#[cfg_attr(not(unix), allow(dead_code))]
fn encode_wake_payload(token: Option<&str>) -> Vec<u8> {
    if let Some(tok) = token {
        let sanitized = tok.trim();
        if !sanitized.is_empty()
            && !sanitized.contains(['\r', '\n', '\0'])
            && "SHOW:".len() + sanitized.len() <= MAX_WAKE_PAYLOAD_BYTES
        {
            return format!("SHOW:{sanitized}").into_bytes();
        }
    }
    b"SHOW".to_vec()
}

#[cfg_attr(not(unix), allow(dead_code))]
fn parse_wake_stream(reader: impl std::io::Read) -> Option<Option<String>> {
    use std::io::Read as _;
    let mut buf = Vec::new();
    let _ = reader
        .take((MAX_WAKE_PAYLOAD_BYTES + 1) as u64)
        .read_to_end(&mut buf);
    if buf.len() > MAX_WAKE_PAYLOAD_BYTES {
        if buf.starts_with(b"SHOW:") {
            log::warn!("单实例唤醒负载超过长度上限，丢弃截断的 activation token");
            return Some(None);
        }
        return None;
    }
    parse_wake_payload(&buf)
}

fn parse_wake_payload(bytes: &[u8]) -> Option<Option<String>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let trimmed = text.trim_end_matches(['\r', '\n', '\0']).trim();
    if trimmed == "SHOW" {
        return Some(None);
    }
    if let Some(rest) = trimmed.strip_prefix("SHOW:") {
        let token = rest.trim();
        return Some((!token.is_empty()).then(|| token.to_string()));
    }
    None
}

/// 尝试获取单实例锁。
/// - 若当前为主实例，启动后台唤醒监听线程并返回 `Some(InstanceGuard)`；
/// - 若已有实例运行：非 `--autostart` 启动时通知已有实例显示窗口，然后返回 `None`。
pub fn acquire_or_wake(
    is_autostart: bool,
    on_wake: impl Fn(Option<String>) + Send + 'static,
) -> Option<InstanceGuard> {
    let instance = match SingleInstance::new(LOCK_NAME) {
        Ok(i) => i,
        Err(e) => {
            log::warn!("创建单实例锁失败，继续启动: {e}");
            return Some(InstanceGuard { _guard: None });
        }
    };

    if instance.is_single() {
        spawn_wake_listener(on_wake);
        Some(InstanceGuard {
            _guard: Some(instance),
        })
    } else {
        if !is_autostart {
            send_wake_signal();
        }
        None
    }
}

#[cfg(windows)]
fn send_wake_signal() {
    use std::fs::OpenOptions;
    use std::io::Write;
    if let Ok(mut pipe) = OpenOptions::new().write(true).open(PIPE_NAME) {
        let _ = pipe.write_all(b"SHOW");
        let _ = pipe.flush();
    }
}

#[cfg(windows)]
fn spawn_wake_listener(on_wake: impl Fn(Option<String>) + Send + 'static) {
    thread::spawn(move || {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
        use windows::Win32::Storage::FileSystem::{ReadFile, PIPE_ACCESS_INBOUND};
        use windows::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        };

        let wide: Vec<u16> = OsStr::new(PIPE_NAME)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        loop {
            let pipe = unsafe {
                CreateNamedPipeW(
                    PCWSTR(wide.as_ptr()),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    PIPE_UNLIMITED_INSTANCES,
                    0,
                    64,
                    0,
                    None,
                )
            };
            if pipe == INVALID_HANDLE_VALUE || pipe.is_invalid() {
                log::warn!("CreateNamedPipeW 失败，停止单实例唤醒监听");
                break;
            }

            let connected = unsafe { ConnectNamedPipe(pipe, None) };
            let is_connected = match connected {
                Ok(()) => true,
                Err(ref err) => err.code() == ERROR_PIPE_CONNECTED.to_hresult(),
            };
            if is_connected {
                let mut buf = [0u8; 64];
                let mut read = 0u32;
                let ok = unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut read), None) };
                if ok.is_ok() {
                    if let Some(token) = parse_wake_payload(&buf[..read as usize]) {
                        on_wake(token);
                    }
                }
                unsafe {
                    let _ = DisconnectNamedPipe(pipe);
                }
            }
            unsafe {
                let _ = CloseHandle(pipe);
            }
        }
    });
}

#[cfg(unix)]
fn socket_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("miniserve-gui-wake.sock")
}

#[cfg(unix)]
fn send_wake_signal() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    let path = socket_path();
    if let Ok(mut stream) = UnixStream::connect(path) {
        let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
        let payload = encode_wake_payload(token.as_deref());
        let _ = stream.write_all(&payload);
    }
}

#[cfg(unix)]
fn spawn_wake_listener(on_wake: impl Fn(Option<String>) + Send + 'static) {
    thread::spawn(move || {
        use std::os::unix::net::UnixListener;
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else {
            log::warn!("绑定单实例 Unix socket 失败: {}", path.display());
            return;
        };
        {
            use std::os::unix::fs::PermissionsExt;
            if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
            {
                log::warn!("收紧单实例唤醒 socket 权限失败: {e}");
            }
        }
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(200)));
            if let Some(token) = parse_wake_stream(stream) {
                on_wake(token);
            }
        }
    });
}

#[cfg(not(any(windows, unix)))]
fn send_wake_signal() {}

#[cfg(not(any(windows, unix)))]
fn spawn_wake_listener(_on_wake: impl Fn(Option<String>) + Send + 'static) {}

#[cfg(test)]
mod tests {
    use super::{
        encode_wake_payload, parse_wake_payload, parse_wake_stream, MAX_WAKE_PAYLOAD_BYTES,
    };

    #[test]
    fn test_encode_wake_payload() {
        assert_eq!(encode_wake_payload(None), b"SHOW");
        assert_eq!(encode_wake_payload(Some("")), b"SHOW");
        assert_eq!(encode_wake_payload(Some("   ")), b"SHOW");
        assert_eq!(encode_wake_payload(Some("bad\ntoken")), b"SHOW");
        assert_eq!(encode_wake_payload(Some(" tok-123 ")), b"SHOW:tok-123");
        let oversized = "a".repeat(MAX_WAKE_PAYLOAD_BYTES);
        assert_eq!(encode_wake_payload(Some(&oversized)), b"SHOW");
    }

    #[test]
    fn test_parse_wake_payload() {
        assert_eq!(parse_wake_payload(b"SHOW"), Some(None));
        assert_eq!(
            parse_wake_payload(b"SHOW:abc-123\n"),
            Some(Some("abc-123".to_string()))
        );
        assert_eq!(parse_wake_payload(b"SHOW:   "), Some(None));
        assert_eq!(parse_wake_payload(b"OTHER"), None);
        assert_eq!(parse_wake_payload(&[0xff, 0xfe]), None);
    }

    #[test]
    fn test_parse_wake_stream() {
        assert_eq!(parse_wake_stream(&b"SHOW"[..]), Some(None));
        assert_eq!(
            parse_wake_stream(&b"SHOW:tok-123"[..]),
            Some(Some("tok-123".to_string()))
        );
        let oversized_show = format!("SHOW:{}", "x".repeat(2000));
        assert_eq!(parse_wake_stream(oversized_show.as_bytes()), Some(None));
        let oversized_garbage = vec![b'z'; 2000];
        assert_eq!(parse_wake_stream(oversized_garbage.as_slice()), None);
    }
}

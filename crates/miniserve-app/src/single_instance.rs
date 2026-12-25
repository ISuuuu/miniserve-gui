use std::thread;

use single_instance::SingleInstance;

const LOCK_NAME: &str = "com.kim.miniserve-gui.single-instance";
#[cfg(windows)]
const PIPE_NAME: &str = r"\\.\pipe\com.kim.miniserve-gui.wake";

pub struct InstanceGuard {
    _guard: Option<SingleInstance>,
}

/// 尝试获取单实例锁。
/// - 若当前为主实例，启动后台唤醒监听线程并返回 `Some(InstanceGuard)`；
/// - 若已有实例运行：非 `--autostart` 启动时通知已有实例显示窗口，然后返回 `None`。
pub fn acquire_or_wake(
    is_autostart: bool,
    on_wake: impl Fn() + Send + 'static,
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
fn spawn_wake_listener(on_wake: impl Fn() + Send + 'static) {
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
                let mut buf = [0u8; 16];
                let mut read = 0u32;
                let ok = unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut read), None) };
                if ok.is_ok() && buf[..read as usize].starts_with(b"SHOW") {
                    on_wake();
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
        let _ = stream.write_all(b"SHOW");
    }
}

#[cfg(unix)]
fn spawn_wake_listener(on_wake: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        use std::io::Read;
        use std::os::unix::net::UnixListener;
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = UnixListener::bind(&path) else {
            log::warn!("绑定单实例 Unix socket 失败: {}", path.display());
            return;
        };
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let mut buf = [0u8; 16];
            if let Ok(n) = s.read(&mut buf) {
                if buf[..n].starts_with(b"SHOW") {
                    on_wake();
                }
            }
        }
    });
}

#[cfg(not(any(windows, unix)))]
fn send_wake_signal() {}

#[cfg(not(any(windows, unix)))]
fn spawn_wake_listener(_on_wake: impl Fn() + Send + 'static) {}

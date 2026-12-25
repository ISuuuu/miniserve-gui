use std::process::Child;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub use crate::config::ServerConfig;

// ============ Types ============

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub exists: bool,
    pub version: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub url: Option<String>,
    pub urls: Vec<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct QrImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub png_bytes: Vec<u8>,
}

/// 由 `miniserve-core` 后台任务推送给 GUI 层的事件。
#[derive(Debug, Clone)]
pub enum AppEvent {
    EngineDownloadProgress(f64),
    UpdateDownloadProgress { downloaded: u64, total: u64 },
    ServerStarted(Vec<String>),
    ServerStopped,
    ServerLogBatch(Vec<String>),
}

pub type EventSender = Sender<AppEvent>;

// ============ State ============

pub struct AppState {
    pub child: Mutex<Option<Child>>,
    pub server_url: Mutex<Option<String>>,
    /// 防止并发启动：同一时间只允许一个 start_server 执行
    pub starting: AtomicBool,
    /// 引擎版本缓存：避免每次 get_engine_status 都 spawn 子进程查询（下载引擎后失效）
    pub engine_version_cache: Mutex<Option<String>>,
    #[cfg(windows)]
    pub job_handle: Mutex<Option<*mut std::ffi::c_void>>,
}

// SAFETY: job_handle is protected by Mutex, and Win32 handles are safe to send between threads
#[cfg(windows)]
unsafe impl Send for AppState {}
#[cfg(windows)]
unsafe impl Sync for AppState {}

impl Default for AppState {
    fn default() -> Self {
        Self {
            child: Mutex::new(None),
            server_url: Mutex::new(None),
            starting: AtomicBool::new(false),
            engine_version_cache: Mutex::new(None),
            #[cfg(windows)]
            job_handle: Mutex::new(None),
        }
    }
}

impl AppState {
    /// Kill child process and clean up job object. Idempotent.
    pub fn kill_child(&self) -> Result<(), String> {
        let mut child_guard = self.child.lock().map_err(|e| e.to_string())?;
        if let Some(mut c) = child_guard.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        drop(child_guard);

        #[cfg(windows)]
        {
            if let Ok(mut job_guard) = self.job_handle.lock() {
                if let Some(job) = job_guard.take() {
                    unsafe {
                        crate::job_object::close_job(job);
                    }
                }
            }
        }
        Ok(())
    }
}

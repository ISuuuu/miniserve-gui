pub mod autostart;
pub mod config;
pub mod engine;
pub mod http;
pub mod i18n;
#[cfg(windows)]
pub mod job_object;
pub mod portable_updater;
pub mod qr;
pub mod server;
pub mod state;
pub mod updater;
pub mod utils;

/// 便携版更新 helper 进程入口。必须在 main() 最开头调用（GUI 初始化之前）。
pub fn run_portable_update_helper_if_requested() -> bool {
    portable_updater::run_helper_if_requested()
}

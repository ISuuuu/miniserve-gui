#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod single_instance;
mod tray;
mod ui;
mod window_ctrl;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use gpui_kit::*;
use miniserve_core::autostart;
use miniserve_core::config::load_config;
use miniserve_core::state::AppState;

use crate::app::{MiniserveApp, UiMsg};

fn main() {
    // 便携版更新 helper 进程入口：必须在一切 GUI/单实例初始化之前判定
    if miniserve_core::run_portable_update_helper_if_requested() {
        return;
    }

    #[cfg(debug_assertions)]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    #[cfg(not(debug_assertions))]
    if std::env::var_os("RUST_LOG").is_some() {
        env_logger::Builder::from_env(env_logger::Env::default()).init();
    }

    // 非阻塞清理便携版更新残留的工作目录
    miniserve_core::portable_updater::schedule_cleanup_from_environment();

    // 仅在正式版中同步开机自启路径
    #[cfg(not(debug_assertions))]
    if let Err(e) = autostart::sync_if_enabled() {
        log::warn!("同步开机自启路径失败: {}", e);
    }

    let is_autostart = autostart::is_autostart_launch();
    let config = load_config().unwrap_or_default();

    let (tx, rx) = async_channel::unbounded::<UiMsg>();
    let tx_wake = tx.clone();
    let Some(_instance_guard) = single_instance::acquire_or_wake(is_autostart, move || {
        let _ = tx_wake.send_blocking(UiMsg::ShowWindow);
    }) else {
        return;
    };

    let core_state = Arc::new(AppState::default());
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime"),
    );
    let is_quitting = Arc::new(AtomicBool::new(false));
    let silent_launch = is_autostart && config.silent_start;

    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("miniserve-gui".into()),
                    ..Default::default()
                }),
                show: !silent_launch,
                focus: !silent_launch,
                ..Default::default()
            };

            let core_state = core_state.clone();
            let runtime = runtime.clone();
            let tx = tx.clone();
            let rx = rx.clone();
            let config = config.clone();
            let is_quitting = is_quitting.clone();

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    MiniserveApp::new(
                        window,
                        cx,
                        config,
                        core_state,
                        runtime,
                        tx,
                        rx,
                        is_autostart,
                        is_quitting,
                    )
                })
            })
            .detach_and_log_err(cx);
        });
}

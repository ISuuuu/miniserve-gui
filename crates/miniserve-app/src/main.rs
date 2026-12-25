#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod single_instance;
mod tray;
mod ui;
mod window_ctrl;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_channel::{Receiver, Sender};
use gpui_kit::*;
use miniserve_core::autostart;
use miniserve_core::config::{load_config, save_config, ServerConfig};
use miniserve_core::i18n::{resolve_locale, text};
use miniserve_core::state::AppState;

use crate::app::{
    handle_headless_msg, spawn_check_engine, spawn_check_update, ActiveWindow, MiniserveApp,
    SharedAppSnapshot, SharedInstanceGuard, SharedTray, UiMsg,
};
use crate::tray::TrayController;
use crate::window_ctrl::{activate_new_window, extract_hwnd, show_window};

const BASE_WINDOW_WIDTH: f32 = 1100.0;
const BASE_WINDOW_HEIGHT: f32 = 700.0;
const MIN_WINDOW_WIDTH: f32 = 820.0;
const MIN_WINDOW_HEIGHT: f32 = 580.0;

fn initial_window_sizes(is_linux: bool) -> (Size<Pixels>, Size<Pixels>) {
    let extra_height = if is_linux {
        gpui_kit::component::TITLE_BAR_HEIGHT
    } else {
        px(0.0)
    };
    (
        size(px(BASE_WINDOW_WIDTH), px(BASE_WINDOW_HEIGHT) + extra_height),
        size(px(MIN_WINDOW_WIDTH), px(MIN_WINDOW_HEIGHT) + extra_height),
    )
}

#[allow(clippy::too_many_arguments)]
fn open_main_window(
    cx: &mut App,
    show: bool,
    trigger_initial_probes: bool,
    activation_token: Option<String>,
    shared: Arc<Mutex<SharedAppSnapshot>>,
    core_state: Arc<AppState>,
    runtime: Arc<tokio::runtime::Runtime>,
    tx: Sender<UiMsg>,
    is_quitting: Arc<AtomicBool>,
    tray: SharedTray,
    instance_guard: SharedInstanceGuard,
    active_window: ActiveWindow,
) {
    let (initial_size, min_size) = initial_window_sizes(cfg!(target_os = "linux"));
    let bounds = Bounds::centered(None, initial_size, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(min_size),
        app_id: Some("miniserve-gui".into()),
        titlebar: Some(TitlebarOptions {
            title: Some("miniserve-gui".into()),
            ..Default::default()
        }),
        show,
        focus: show,
        ..Default::default()
    };

    let active_window_store = active_window.clone();
    let core_state_probe = core_state.clone();
    let runtime_probe = runtime.clone();
    let tx_probe = tx.clone();
    gpui_kit::open_window(options, cx, move |window, cx| {
        let handle = window.window_handle();
        let view = cx.new(|cx| {
            MiniserveApp::new(
                window,
                cx,
                shared,
                core_state,
                runtime,
                tx,
                is_quitting,
                tray,
                instance_guard,
                active_window,
            )
        });
        if let Ok(mut slot) = active_window_store.lock() {
            *slot = Some((handle, view.clone()));
        }
        activate_new_window(window, activation_token.as_deref());
        // 在窗口句柄注册完成之后再发起启动探测，防止探测结果抢在窗口注册前被 headless 分支消费
        if trigger_initial_probes {
            spawn_check_engine(core_state_probe, runtime_probe.clone(), tx_probe.clone());
            spawn_check_update(runtime_probe, tx_probe, true);
        }
        view
    })
    .detach_and_log_err(cx);
}

#[allow(clippy::too_many_arguments)]
fn spawn_app_message_loop(
    cx: &mut App,
    rx: Receiver<UiMsg>,
    tx: Sender<UiMsg>,
    shared: Arc<Mutex<SharedAppSnapshot>>,
    core_state: Arc<AppState>,
    runtime: Arc<tokio::runtime::Runtime>,
    is_quitting: Arc<AtomicBool>,
    tray: SharedTray,
    instance_guard: SharedInstanceGuard,
    active_window: ActiveWindow,
) {
    cx.spawn(async move |cx| {
        while let Ok(msg) = rx.recv().await {
            match msg {
                UiMsg::QuitApp => {
                    let existing = active_window.lock().ok().and_then(|s| s.clone());
                    let flushed_via_window = existing
                        .and_then(|(handle, view)| {
                            handle
                                .update(cx, |_, _, cx| {
                                    view.update(cx, |this, _| this.flush_pending_save());
                                })
                                .ok()
                        })
                        .is_some();
                    if !flushed_via_window {
                        if let Ok(mut snap) = shared.lock() {
                            if snap.config_dirty {
                                snap.config_dirty = false;
                                if let Err(e) = save_config(&snap.config) {
                                    log::error!("退出前保存配置失败: {e}");
                                }
                            }
                        }
                    }
                    is_quitting.store(true, Ordering::SeqCst);
                    tray.borrow_mut().take();
                    let _ = core_state.kill_child();
                    instance_guard.borrow_mut().take();
                    cx.update(|cx| cx.quit());
                    break;
                }
                UiMsg::ShowWindow(activation_token) => {
                    let existing = active_window.lock().ok().and_then(|s| s.clone());
                    let shown = match existing {
                        Some((handle, _)) => handle
                            .update(cx, |_, window, _| {
                                show_window(
                                    extract_hwnd(window),
                                    window,
                                    activation_token.as_deref(),
                                );
                            })
                            .is_ok(),
                        None => false,
                    };
                    if !shown {
                        if let Ok(mut s) = active_window.lock() {
                            *s = None;
                        }
                        let shared = shared.clone();
                        let core_state = core_state.clone();
                        let runtime = runtime.clone();
                        let tx = tx.clone();
                        let is_quitting = is_quitting.clone();
                        let tray = tray.clone();
                        let instance_guard = instance_guard.clone();
                        let active_window = active_window.clone();
                        cx.update(|cx| {
                            open_main_window(
                                cx,
                                true,
                                false,
                                activation_token,
                                shared,
                                core_state,
                                runtime,
                                tx,
                                is_quitting,
                                tray,
                                instance_guard,
                                active_window,
                            );
                        });
                    }
                }
                other => {
                    let mut pending = Some(other);
                    let existing = active_window.lock().ok().and_then(|s| s.clone());
                    if let Some((handle, view)) = existing {
                        let res = handle.update(cx, |_, window, cx| {
                            view.update(cx, |this, cx| {
                                if let Some(m) = pending.take() {
                                    this.handle_msg(m, window, cx)
                                } else {
                                    false
                                }
                            })
                        });
                        if let Ok(should_quit) = res {
                            if should_quit {
                                break;
                            }
                            continue;
                        }
                        // 窗口已失效，清除句柄并回退到 headless 处理，避免消息丢失
                        if let Ok(mut s) = active_window.lock() {
                            *s = None;
                        }
                    }
                    if let Some(unhandled) = pending {
                        handle_headless_msg(
                            unhandled,
                            &shared,
                            &core_state,
                            &runtime,
                            &tx,
                            &tray,
                            &instance_guard,
                        );
                    }
                }
            }
        }
    })
    .detach();
}

fn backup_broken_config_at(path: &Path) {
    if !path.exists() {
        return;
    }
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".bad");
    let backup_path = Path::new(&backup);
    match std::fs::rename(path, backup_path) {
        Ok(()) => log::warn!("已将损坏配置备份到 {}", backup_path.display()),
        Err(e) => log::error!("备份损坏配置失败: {e}"),
    }
}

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
    let config = match load_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            log::error!("读取配置失败，将备份原文件并使用默认配置: {e}");
            backup_broken_config_at(&miniserve_core::utils::get_config_path());
            ServerConfig::default()
        }
    };

    let (tx, rx) = async_channel::unbounded::<UiMsg>();
    let tx_wake = tx.clone();
    let Some(instance_guard) =
        single_instance::acquire_or_wake(is_autostart, move |activation_token| {
            let _ = tx_wake.send_blocking(UiMsg::ShowWindow(activation_token));
        })
    else {
        return;
    };
    let instance_guard: SharedInstanceGuard = Rc::new(RefCell::new(Some(instance_guard)));

    let core_state = Arc::new(AppState::default());
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to build tokio runtime"),
    );
    let is_quitting = Arc::new(AtomicBool::new(false));
    let silent_launch = is_autostart && config.silent_start;
    let initial_locale = resolve_locale(&config.language);
    let autostart_enabled = autostart::is_enabled().unwrap_or(false);
    let shared = Arc::new(Mutex::new(SharedAppSnapshot::new(
        config,
        initial_locale,
        is_autostart,
        autostart_enabled,
    )));

    gpui_kit::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(assets::AppAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            // 初始化系统托盘（应用生命周期内常驻，退出时显式销毁避免残留幽灵图标）
            let tx_show = tx.clone();
            let tx_quit = tx.clone();
            let tray_handle = match TrayController::new(
                text(initial_locale, "tray.show"),
                text(initial_locale, "tray.quit"),
                move |activation_token| {
                    let _ = tx_show.send_blocking(UiMsg::ShowWindow(activation_token));
                },
                move || {
                    let _ = tx_quit.send_blocking(UiMsg::QuitApp);
                },
            ) {
                Ok(t) => Some(t),
                Err(e) => {
                    log::warn!("系统托盘初始化失败: {e}");
                    None
                }
            };
            let tray: SharedTray = Rc::new(RefCell::new(tray_handle));
            let active_window: ActiveWindow = Arc::new(Mutex::new(None));

            // App 级消息路由（支持 Linux 关窗销毁后继续在后台响应托盘和核心事件）
            spawn_app_message_loop(
                cx,
                rx.clone(),
                tx.clone(),
                shared.clone(),
                core_state.clone(),
                runtime.clone(),
                is_quitting.clone(),
                tray.clone(),
                instance_guard.clone(),
                active_window.clone(),
            );

            // Windows 保持隐藏窗口以复用 HWND；非 Windows 静默启动时暂不创建窗口，点击托盘后再打开
            let should_open_window = cfg!(windows) || !silent_launch;
            if should_open_window {
                open_main_window(
                    cx,
                    !silent_launch,
                    true,
                    None,
                    shared.clone(),
                    core_state.clone(),
                    runtime.clone(),
                    tx.clone(),
                    is_quitting.clone(),
                    tray.clone(),
                    instance_guard.clone(),
                    active_window.clone(),
                );
            } else {
                // 无窗口静默启动时直接发起后台探测
                spawn_check_engine(core_state.clone(), runtime.clone(), tx.clone());
                spawn_check_update(runtime.clone(), tx.clone(), true);
            }
        });
}

#[cfg(test)]
mod tests {
    use gpui_kit::{px, size};

    use super::{
        backup_broken_config_at, initial_window_sizes, BASE_WINDOW_HEIGHT, BASE_WINDOW_WIDTH,
        MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
    };

    #[test]
    fn test_initial_window_sizes() {
        let (win_initial, win_min) = initial_window_sizes(false);
        assert_eq!(
            win_initial,
            size(px(BASE_WINDOW_WIDTH), px(BASE_WINDOW_HEIGHT))
        );
        assert_eq!(win_min, size(px(MIN_WINDOW_WIDTH), px(MIN_WINDOW_HEIGHT)));

        let (linux_initial, linux_min) = initial_window_sizes(true);
        let extra = gpui_kit::component::TITLE_BAR_HEIGHT;
        assert_eq!(
            linux_initial,
            size(px(BASE_WINDOW_WIDTH), px(BASE_WINDOW_HEIGHT) + extra)
        );
        assert_eq!(
            linux_min,
            size(px(MIN_WINDOW_WIDTH), px(MIN_WINDOW_HEIGHT) + extra)
        );
    }

    #[test]
    fn test_backup_broken_config_at() {
        let dir = std::env::temp_dir().join(format!(
            "msgui-backup-cfg-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        std::fs::write(&cfg_path, "{ invalid json").unwrap();

        backup_broken_config_at(&cfg_path);

        assert!(!cfg_path.exists());
        let backup_path = dir.join("config.json.bad");
        assert_eq!(
            std::fs::read_to_string(&backup_path).unwrap(),
            "{ invalid json"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

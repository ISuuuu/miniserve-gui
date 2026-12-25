use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::Sender;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{IndexPath, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use miniserve_core::autostart;
use miniserve_core::config::{add_path_history, remove_path_history, save_config, ServerConfig};
use miniserve_core::engine::{download_engine, get_engine_status};
use miniserve_core::i18n::{resolve_locale, text, translate_update_error, Locale};
use miniserve_core::qr::generate_qr_image;
use miniserve_core::server::{start_server, stop_server};
use miniserve_core::state::{AppEvent, AppState, EngineStatus, ServerStatus};
use miniserve_core::updater::{
    check_for_update, download_and_install_update, get_package_type, AvailableUpdate,
    InstallOutcome, PackageType,
};

use crate::assets::APP_ICON_PNG;
use crate::single_instance::InstanceGuard;
use crate::tray::TrayController;
use crate::ui;
#[cfg(windows)]
use crate::window_ctrl::hide_window;
use crate::window_ctrl::{extract_hwnd, show_window};

const MAX_LOG_LINES: usize = 200;

#[derive(Debug, Clone)]
pub struct SelectOption {
    pub label: SharedString,
    pub value: SharedString,
}

impl SelectOption {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

impl SelectItem for SelectOption {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub id: u64,
    pub text: String,
}

pub enum UiMsg {
    ShowWindow(Option<String>),
    QuitApp,
    CoreEvent(AppEvent),
    EngineChecked(Result<EngineStatus, String>),
    EngineDownloaded(Result<String, String>),
    ServerStartFinished {
        silent: bool,
        path: String,
        result: Result<ServerStatus, String>,
    },
    ServerStopFinished(Result<(), String>),
    QrGenerated {
        request_id: u64,
        images: Vec<Option<Arc<Image>>>,
    },
    FolderPicked(Option<String>),
    UpdateChecked {
        silent: bool,
        result: Result<Option<AvailableUpdate>, String>,
    },
    UpdateInstallFinished(Result<InstallOutcome, String>),
    AutostartUpdated(Result<bool, String>),
    ClearCopyBadge {
        idx: usize,
        token: u64,
    },
    DebouncedSave(u64),
}

/// 跨窗口生命周期共享的应用状态快照（支持 Linux 关窗销毁后继续后台运行与重建窗口）。
pub struct SharedAppSnapshot {
    pub config: ServerConfig,
    pub locale: Locale,
    pub is_autostart_launch: bool,

    pub engine_status: EngineStatus,
    pub engine_downloading: bool,
    pub engine_progress: f64,

    pub server_status: ServerStatus,
    pub server_urls: Vec<String>,
    pub server_loading: bool,
    pub qr_images: Vec<Option<Arc<Image>>>,
    pub qr_request_id: u64,

    pub logs: Vec<LogEntry>,
    pub next_log_id: u64,

    pub autostart_enabled: bool,

    pub has_update: bool,
    pub available_update: Option<AvailableUpdate>,
    pub checking_update: bool,
    pub update_downloading: bool,
    pub update_progress: f64,

    pub save_debounce_gen: u64,
    pub config_dirty: bool,
}

impl SharedAppSnapshot {
    pub fn new(
        config: ServerConfig,
        locale: Locale,
        is_autostart_launch: bool,
        autostart_enabled: bool,
    ) -> Self {
        Self {
            config,
            locale,
            is_autostart_launch,
            engine_status: EngineStatus {
                exists: false,
                version: None,
                path: String::new(),
            },
            engine_downloading: false,
            engine_progress: 0.0,
            server_status: ServerStatus {
                running: false,
                pid: None,
                url: None,
                urls: Vec::new(),
                port: None,
            },
            server_urls: Vec::new(),
            server_loading: false,
            qr_images: Vec::new(),
            qr_request_id: 0,
            logs: Vec::new(),
            next_log_id: 1,
            autostart_enabled,
            has_update: false,
            available_update: None,
            checking_update: false,
            update_downloading: false,
            update_progress: 0.0,
            save_debounce_gen: 0,
            config_dirty: false,
        }
    }

    fn push_log(&mut self, line: String) {
        self.push_logs(vec![line]);
    }

    fn push_logs(&mut self, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        for line in lines {
            self.logs.push(LogEntry {
                id: self.next_log_id,
                text: line,
            });
            self.next_log_id += 1;
        }
        if self.logs.len() > MAX_LOG_LINES {
            let drain = self.logs.len() - MAX_LOG_LINES;
            self.logs.drain(0..drain);
        }
    }
}

pub fn spawn_check_engine(
    state: Arc<AppState>,
    runtime: Arc<tokio::runtime::Runtime>,
    tx: Sender<UiMsg>,
) {
    runtime.spawn(async move {
        let result = get_engine_status(&state).await;
        let _ = tx.send(UiMsg::EngineChecked(result)).await;
    });
}

pub fn spawn_check_update(runtime: Arc<tokio::runtime::Runtime>, tx: Sender<UiMsg>, silent: bool) {
    let version = env!("CARGO_PKG_VERSION").to_string();
    runtime.spawn(async move {
        let result = check_for_update(&version).await;
        let _ = tx.send(UiMsg::UpdateChecked { silent, result }).await;
    });
}

fn spawn_generate_qr_codes_bg(
    runtime: &Arc<tokio::runtime::Runtime>,
    tx: &Sender<UiMsg>,
    request_id: u64,
    urls: Vec<String>,
) {
    let tx = tx.clone();
    runtime.spawn(async move {
        let images = tokio::task::spawn_blocking(move || {
            urls.into_iter()
                .map(|url| {
                    generate_qr_image(&url)
                        .ok()
                        .map(|qr| Arc::new(Image::from_bytes(ImageFormat::Png, qr.png_bytes)))
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        let _ = tx.send(UiMsg::QrGenerated { request_id, images }).await;
    });
}

fn spawn_start_server_bg(
    runtime: &Arc<tokio::runtime::Runtime>,
    core_state: &Arc<AppState>,
    ui_tx: &Sender<UiMsg>,
    cfg: ServerConfig,
    silent: bool,
) {
    let target_path = cfg.path.clone();
    let state = core_state.clone();
    let ui_tx = ui_tx.clone();
    let (core_tx, core_rx) = std::sync::mpsc::channel();
    spawn_core_event_bridge(core_rx, ui_tx.clone());

    runtime.spawn(async move {
        let result = start_server(cfg, &state, Some(core_tx)).await;
        let _ = ui_tx
            .send(UiMsg::ServerStartFinished {
                silent,
                path: target_path,
                result,
            })
            .await;
    });
}

pub type ActiveWindow = Arc<Mutex<Option<(AnyWindowHandle, Entity<MiniserveApp>)>>>;
pub type SharedTray = Rc<RefCell<Option<TrayController>>>;
pub type SharedInstanceGuard = Rc<RefCell<Option<InstanceGuard>>>;

/// 在无窗口驻留托盘状态（Linux 静默启动或关闭主窗口后）处理后台消息。
pub fn handle_headless_msg(
    msg: UiMsg,
    shared: &Arc<Mutex<SharedAppSnapshot>>,
    core_state: &Arc<AppState>,
    runtime: &Arc<tokio::runtime::Runtime>,
    tx: &Sender<UiMsg>,
    tray: &SharedTray,
    instance_guard: &SharedInstanceGuard,
) {
    let Ok(mut snap) = shared.lock() else {
        return;
    };
    let locale = snap.locale;
    match msg {
        UiMsg::ShowWindow(_) | UiMsg::QuitApp => {}
        UiMsg::CoreEvent(event) => match event {
            AppEvent::EngineDownloadProgress(pct) => {
                snap.engine_progress = pct.clamp(0.0, 100.0);
            }
            AppEvent::UpdateDownloadProgress { downloaded, total } => {
                if total > 0 {
                    snap.update_progress = ((downloaded as f64 / total as f64) * 100.0).min(99.9);
                }
            }
            AppEvent::ServerStarted(urls) => {
                snap.push_log(format!("Server event: {:?}", urls));
            }
            AppEvent::ServerStopped => {}
            AppEvent::ServerProcessEnded(pid) => {
                if snap.server_status.running
                    && snap.server_status.pid == Some(pid)
                    && core_state.reap_exited_child(pid)
                {
                    snap.server_status = ServerStatus {
                        running: false,
                        pid: None,
                        url: None,
                        urls: Vec::new(),
                        port: None,
                    };
                    snap.server_urls.clear();
                    snap.qr_images.clear();
                    snap.qr_request_id = snap.qr_request_id.wrapping_add(1);
                    snap.push_log(text(locale, "messages.serviceExitedUnexpectedly").to_string());
                }
            }
            AppEvent::ServerLogBatch(batch) => {
                snap.push_logs(batch);
            }
        },
        UiMsg::EngineChecked(result) => match result {
            Ok(status) => {
                let was_autostart = snap.is_autostart_launch;
                snap.is_autostart_launch = false;
                snap.engine_status = status;
                if was_autostart && snap.engine_status.exists && !snap.config.path.is_empty() {
                    snap.server_loading = true;
                    let cfg = snap.config.clone();
                    snap.push_log(text(locale, "messages.startingService").to_string());
                    drop(snap);
                    spawn_start_server_bg(runtime, core_state, tx, cfg, true);
                }
            }
            Err(e) => {
                snap.push_log(format!("Check engine failed: {e}"));
            }
        },
        UiMsg::EngineDownloaded(result) => {
            snap.engine_downloading = false;
            if result.is_ok() {
                snap.engine_progress = 100.0;
                drop(snap);
                spawn_check_engine(core_state.clone(), runtime.clone(), tx.clone());
            }
        }
        UiMsg::ServerStartFinished { path, result, .. } => {
            snap.server_loading = false;
            match result {
                Ok(status) => {
                    let urls = if !status.urls.is_empty() {
                        status.urls.clone()
                    } else {
                        status.url.clone().into_iter().collect()
                    };
                    snap.server_status = status;
                    snap.server_urls = urls.clone();
                    if add_path_history(&mut snap.config, &path) {
                        snap.save_debounce_gen = snap.save_debounce_gen.wrapping_add(1);
                        snap.config_dirty = false;
                        if let Err(e) = save_config(&snap.config) {
                            log::error!("保存配置失败: {e}");
                        }
                    }
                    if !urls.is_empty() {
                        let joined = urls.join(", ");
                        snap.push_log(match locale {
                            Locale::ZhCn => format!("服务已启动: {joined}"),
                            Locale::En => format!("Service started: {joined}"),
                        });
                        snap.qr_request_id = snap.qr_request_id.wrapping_add(1);
                        let req_id = snap.qr_request_id;
                        drop(snap);
                        spawn_generate_qr_codes_bg(runtime, tx, req_id, urls);
                    }
                }
                Err(e) => {
                    snap.push_log(match locale {
                        Locale::ZhCn => format!("启动失败: {e}"),
                        Locale::En => format!("Start failed: {e}"),
                    });
                }
            }
        }
        UiMsg::ServerStopFinished(result) => {
            snap.server_loading = false;
            if result.is_ok() {
                snap.server_status = ServerStatus {
                    running: false,
                    pid: None,
                    url: None,
                    urls: Vec::new(),
                    port: None,
                };
                snap.server_urls.clear();
                snap.qr_images.clear();
                snap.qr_request_id = snap.qr_request_id.wrapping_add(1);
                let msg = text(locale, "messages.serviceStopped").to_string();
                snap.push_log(msg);
            }
        }
        UiMsg::QrGenerated { request_id, images } => {
            if request_id == snap.qr_request_id {
                snap.qr_images = images;
            }
        }
        UiMsg::FolderPicked(Some(path)) => {
            snap.config.path = path.clone();
            add_path_history(&mut snap.config, &path);
            snap.save_debounce_gen = snap.save_debounce_gen.wrapping_add(1);
            snap.config_dirty = false;
            if let Err(e) = save_config(&snap.config) {
                log::error!("保存配置失败: {e}");
            }
        }
        UiMsg::FolderPicked(None) => {}
        UiMsg::UpdateChecked { result, .. } => {
            snap.checking_update = false;
            match result {
                Ok(Some(update)) => {
                    snap.has_update = true;
                    snap.available_update = Some(update);
                }
                Ok(None) => {
                    snap.has_update = false;
                    snap.available_update = None;
                }
                Err(_) => {}
            }
        }
        UiMsg::UpdateInstallFinished(result) => {
            snap.update_downloading = false;
            match result {
                Ok(InstallOutcome::ExitImmediately) => {
                    if snap.config_dirty {
                        snap.config_dirty = false;
                        if let Err(e) = save_config(&snap.config) {
                            log::error!("保存配置失败: {e}");
                        }
                    }
                    tray.borrow_mut().take();
                    let _ = core_state.kill_child();
                    instance_guard.borrow_mut().take();
                    std::process::exit(0);
                }
                Ok(InstallOutcome::RelaunchPath(path)) => {
                    if snap.config_dirty {
                        snap.config_dirty = false;
                        if let Err(e) = save_config(&snap.config) {
                            log::error!("保存配置失败: {e}");
                        }
                    }
                    tray.borrow_mut().take();
                    let _ = core_state.kill_child();
                    instance_guard.borrow_mut().take();
                    if let Err(e) = std::process::Command::new(&path).spawn() {
                        log::error!("启动新版应用失败: {e}");
                    }
                    std::process::exit(0);
                }
                Err(e) => {
                    snap.push_log(format!("Update failed: {e}"));
                }
            }
        }
        UiMsg::AutostartUpdated(Ok(enabled)) => {
            snap.autostart_enabled = enabled;
            if !enabled && snap.config.silent_start {
                snap.config.silent_start = false;
                snap.save_debounce_gen = snap.save_debounce_gen.wrapping_add(1);
                snap.config_dirty = false;
                if let Err(e) = save_config(&snap.config) {
                    log::error!("保存配置失败: {e}");
                }
            }
        }
        UiMsg::AutostartUpdated(Err(e)) => {
            log::warn!("设置开机自启失败: {e}");
        }
        UiMsg::ClearCopyBadge { .. } => {}
        UiMsg::DebouncedSave(gen) => {
            if gen == snap.save_debounce_gen {
                snap.config_dirty = false;
                if let Err(e) = save_config(&snap.config) {
                    log::error!("保存配置失败: {e}");
                }
            }
        }
    }
}

pub struct MiniserveApp {
    #[cfg_attr(windows, allow(dead_code))]
    pub shared: Arc<Mutex<SharedAppSnapshot>>,
    pub core_state: Arc<AppState>,
    pub runtime: Arc<tokio::runtime::Runtime>,
    pub tx: Sender<UiMsg>,
    pub is_quitting: Arc<AtomicBool>,
    pub window_hwnd: Option<isize>,
    pub tray: SharedTray,
    pub instance_guard: SharedInstanceGuard,
    pub active_window: ActiveWindow,
    pub app_icon: Option<Arc<Image>>,
    focus_handle: FocusHandle,

    pub config: ServerConfig,
    pub locale: Locale,
    pub is_dark: bool,
    pub is_autostart_launch: bool,

    pub engine_status: EngineStatus,
    pub engine_downloading: bool,
    pub engine_progress: f64,

    pub server_status: ServerStatus,
    pub server_urls: Vec<String>,
    pub server_loading: bool,
    pub qr_images: Vec<Option<Arc<Image>>>,
    pub qr_request_id: u64,
    pub hovered_url_idx: Option<usize>,
    pub url_scroll_handle: ScrollHandle,
    pub copy_success: HashSet<usize>,
    copy_timers: std::collections::HashMap<usize, u64>,

    pub logs: Vec<LogEntry>,
    next_log_id: u64,
    pub log_scroll_handle: ScrollHandle,

    pub path_history_open: bool,
    pub settings_open: bool,
    pub licenses_open: bool,
    pub selected_license_idx: usize,
    pub license_scroll_handle: ScrollHandle,
    pub deb_update_prompt_open: bool,
    pub hovered_feature: Option<&'static str>,

    pub autostart_enabled: bool,
    pub autostart_busy: bool,

    pub has_update: bool,
    pub available_update: Option<AvailableUpdate>,
    pub checking_update: bool,
    pub update_downloading: bool,
    pub update_progress: f64,

    pub port_input: Entity<InputState>,
    pub username_input: Entity<InputState>,
    pub password_input: Entity<InputState>,
    pub title_input: Entity<InputState>,
    pub proxy_input: Entity<InputState>,

    pub interface_select: Entity<SelectState<SearchableVec<SelectOption>>>,
    pub color_scheme_select: Entity<SelectState<SearchableVec<SelectOption>>>,
    pub language_select: Entity<SelectState<SearchableVec<SelectOption>>>,

    save_debounce_gen: u64,
    config_dirty: bool,
    _subscriptions: Vec<Subscription>,
}

fn interface_options(locale: Locale, current_interface: &str) -> Vec<SelectOption> {
    let mut items = vec![
        SelectOption::new(text(locale, "config.interfaceAll"), "::"),
        SelectOption::new(text(locale, "config.interfaceLocal"), "127.0.0.1"),
    ];
    if !current_interface.is_empty()
        && current_interface != "::"
        && current_interface != "127.0.0.1"
    {
        items.push(SelectOption::new(
            current_interface.to_string(),
            current_interface.to_string(),
        ));
    }
    items
}

fn color_scheme_options(locale: Locale) -> Vec<SelectOption> {
    vec![
        SelectOption::new(text(locale, "colorSchemes.squirrel"), "squirrel"),
        SelectOption::new(text(locale, "colorSchemes.archlinux"), "archlinux"),
        SelectOption::new(text(locale, "colorSchemes.ayuDark"), "ayu-dark"),
        SelectOption::new(text(locale, "colorSchemes.zenburn"), "zenburn"),
        SelectOption::new(text(locale, "colorSchemes.monokai"), "monokai"),
    ]
}

fn language_options(locale: Locale) -> Vec<SelectOption> {
    vec![
        SelectOption::new(text(locale, "settings.languageAuto"), "auto"),
        SelectOption::new("简体中文", "zh-CN"),
        SelectOption::new("English", "en"),
    ]
}

fn index_of_option(items: &[SelectOption], value: &str) -> Option<IndexPath> {
    items
        .iter()
        .position(|i| i.value.as_ref() == value)
        .map(IndexPath::new)
}

fn should_render_csd_titlebar(is_linux: bool, decorations: Decorations) -> bool {
    is_linux && matches!(decorations, Decorations::Client { .. })
}

pub(crate) fn handle_linux_window_close(
    is_quitting: &Arc<AtomicBool>,
    core_state: &Arc<AppState>,
    tray: &SharedTray,
    active_window: &ActiveWindow,
    cx: &App,
) {
    if is_quitting.load(Ordering::SeqCst) {
        tray.borrow_mut().take();
        let _ = core_state.kill_child();
    } else if let Ok(mut slot) = active_window.lock() {
        if let Some((_, view)) = slot.take() {
            view.read(cx).sync_to_shared();
        }
    }
}

fn spawn_core_event_bridge(core_rx: std::sync::mpsc::Receiver<AppEvent>, ui_tx: Sender<UiMsg>) {
    std::thread::spawn(move || {
        while let Ok(evt) = core_rx.recv() {
            if ui_tx.send_blocking(UiMsg::CoreEvent(evt)).is_err() {
                break;
            }
        }
    });
}

impl MiniserveApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        shared: Arc<Mutex<SharedAppSnapshot>>,
        core_state: Arc<AppState>,
        runtime: Arc<tokio::runtime::Runtime>,
        tx: Sender<UiMsg>,
        is_quitting: Arc<AtomicBool>,
        tray: SharedTray,
        instance_guard: SharedInstanceGuard,
        active_window: ActiveWindow,
    ) -> Self {
        let (
            config,
            locale,
            is_autostart_launch,
            engine_status,
            engine_downloading,
            engine_progress,
            server_status,
            server_urls,
            server_loading,
            qr_images,
            qr_request_id,
            logs,
            next_log_id,
            autostart_enabled,
            has_update,
            available_update,
            checking_update,
            update_downloading,
            update_progress,
            save_debounce_gen,
            config_dirty,
        ) = {
            let snap = shared.lock().unwrap_or_else(|e| {
                log::error!("shared snapshot mutex poisoned，继续使用已恢复的状态");
                e.into_inner()
            });
            (
                snap.config.clone(),
                snap.locale,
                snap.is_autostart_launch,
                snap.engine_status.clone(),
                snap.engine_downloading,
                snap.engine_progress,
                snap.server_status.clone(),
                snap.server_urls.clone(),
                snap.server_loading,
                snap.qr_images.clone(),
                snap.qr_request_id,
                snap.logs.clone(),
                snap.next_log_id,
                snap.autostart_enabled,
                snap.has_update,
                snap.available_update.clone(),
                snap.checking_update,
                snap.update_downloading,
                snap.update_progress,
                snap.save_debounce_gen,
                snap.config_dirty,
            )
        };

        let is_dark = match config.theme.as_str() {
            "dark" => true,
            "system" => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
            _ => false,
        };
        ui::theme::apply_app_theme(is_dark, Some(window), cx);

        let window_hwnd = extract_hwnd(window);
        let app_icon = Some(Arc::new(Image::from_bytes(
            ImageFormat::Png,
            APP_ICON_PNG.to_vec(),
        )));
        let focus_handle = cx.focus_handle();

        // 拦截窗口关闭事件：Windows 隐藏到托盘，非 Windows 销毁窗口并驻留托盘（退出时清理资源）
        let is_quitting_close = is_quitting.clone();
        let core_state_close = core_state.clone();
        let tray_close = tray.clone();
        let active_window_close = active_window.clone();
        window.on_window_should_close(cx, move |window, cx| {
            if is_quitting_close.load(Ordering::SeqCst) {
                tray_close.borrow_mut().take();
                let _ = core_state_close.kill_child();
                true
            } else {
                #[cfg(windows)]
                {
                    let _ = (&active_window_close, cx);
                    hide_window(extract_hwnd(window));
                    false
                }
                #[cfg(not(windows))]
                {
                    let _ = window;
                    handle_linux_window_close(
                        &is_quitting_close,
                        &core_state_close,
                        &tray_close,
                        &active_window_close,
                        cx,
                    );
                    true
                }
            }
        });

        // 创建表单状态
        let port_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(config.port.to_string())
                .validate(|s, _| {
                    s.is_empty() || (s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()))
                })
        });
        let username_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(text(locale, "config.usernamePlaceholder"))
                .default_value(config.auth_username.clone().unwrap_or_default())
        });
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(text(locale, "config.passwordPlaceholder"))
                .masked(true)
                .default_value(config.auth_password.clone().unwrap_or_default())
        });
        let title_input =
            cx.new(|cx| InputState::new(window, cx).default_value(config.title.clone()));
        let proxy_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(text(locale, "config.proxyPlaceholder"))
                .default_value(config.proxy.clone())
        });

        let iface_items = interface_options(locale, &config.interfaces);
        let iface_idx = index_of_option(&iface_items, &config.interfaces);
        let interface_select =
            cx.new(|cx| SelectState::new(SearchableVec::new(iface_items), iface_idx, window, cx));

        let color_items = color_scheme_options(locale);
        let color_idx = index_of_option(&color_items, &config.color_scheme);
        let color_scheme_select =
            cx.new(|cx| SelectState::new(SearchableVec::new(color_items), color_idx, window, cx));

        let lang_items = language_options(locale);
        let lang_idx = index_of_option(&lang_items, &config.language);
        let language_select =
            cx.new(|cx| SelectState::new(SearchableVec::new(lang_items), lang_idx, window, cx));

        // 订阅输入与下拉变更
        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &port_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let raw = state.read(cx).value();
                    if let Ok(port) = raw.trim().parse::<u16>() {
                        if port >= 1 {
                            this.config.port = port;
                            this.schedule_save(cx);
                        }
                    }
                }
                InputEvent::Blur | InputEvent::PressEnter { .. } => {
                    let raw = state.read(cx).value();
                    let valid = raw.trim().parse::<u16>().ok().filter(|&p| p >= 1);
                    match valid {
                        Some(port) => {
                            if this.config.port != port {
                                this.config.port = port;
                                this.schedule_save(cx);
                            }
                            let canonical = port.to_string();
                            if raw.as_ref() != canonical {
                                state.update(cx, |s, cx| s.set_value(canonical, window, cx));
                            }
                        }
                        None => {
                            let fallback = this.config.port.to_string();
                            state.update(cx, |s, cx| s.set_value(fallback, window, cx));
                        }
                    }
                }
                InputEvent::Focus => {}
            },
        ));
        subs.push(
            cx.subscribe(&username_input, |this, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let val = state.read(cx).value().to_string();
                    this.config.auth_username = if val.is_empty() { None } else { Some(val) };
                    this.schedule_save(cx);
                }
            }),
        );
        subs.push(
            cx.subscribe(&password_input, |this, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let val = state.read(cx).value().to_string();
                    this.config.auth_password = if val.is_empty() { None } else { Some(val) };
                    this.schedule_save(cx);
                }
            }),
        );
        subs.push(
            cx.subscribe(&title_input, |this, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.config.title = state.read(cx).value().to_string();
                    this.schedule_save(cx);
                }
            }),
        );
        subs.push(
            cx.subscribe(&proxy_input, |this, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.config.proxy = state.read(cx).value().to_string();
                    this.schedule_save(cx);
                }
            }),
        );

        subs.push(cx.subscribe(
            &interface_select,
            |this, _, event: &SelectEvent<SearchableVec<SelectOption>>, cx| {
                let SelectEvent::Confirm(Some(value)) = event else {
                    return;
                };
                this.config.interfaces = value.to_string();
                this.schedule_save(cx);
            },
        ));
        subs.push(cx.subscribe(
            &color_scheme_select,
            |this, _, event: &SelectEvent<SearchableVec<SelectOption>>, cx| {
                let SelectEvent::Confirm(Some(value)) = event else {
                    return;
                };
                this.config.color_scheme = value.to_string();
                this.schedule_save(cx);
            },
        ));
        subs.push(cx.subscribe_in(
            &language_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<SelectOption>>, window, cx| {
                let SelectEvent::Confirm(Some(value)) = event else {
                    return;
                };
                this.on_language_change(value.as_ref(), window, cx);
            },
        ));
        subs.push(cx.observe_window_appearance(window, |this, window, cx| {
            if this.config.theme == "system" {
                let is_dark = matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
                if is_dark != this.is_dark {
                    this.is_dark = is_dark;
                    ui::theme::apply_app_theme(is_dark, Some(window), cx);
                }
            }
            cx.notify();
        }));

        Self {
            shared,
            core_state,
            runtime,
            tx,
            is_quitting,
            window_hwnd,
            tray,
            instance_guard,
            active_window,
            app_icon,
            focus_handle,
            config,
            locale,
            is_dark,
            is_autostart_launch,
            engine_status,
            engine_downloading,
            engine_progress,
            server_status,
            server_urls,
            server_loading,
            qr_images,
            qr_request_id,
            hovered_url_idx: None,
            url_scroll_handle: ScrollHandle::new(),
            copy_success: HashSet::new(),
            copy_timers: std::collections::HashMap::new(),
            logs,
            next_log_id,
            log_scroll_handle: ScrollHandle::new(),
            path_history_open: false,
            settings_open: false,
            licenses_open: false,
            selected_license_idx: 0,
            license_scroll_handle: ScrollHandle::new(),
            deb_update_prompt_open: false,
            hovered_feature: None,
            autostart_enabled,
            autostart_busy: false,
            has_update,
            available_update,
            checking_update,
            update_downloading,
            update_progress,
            port_input,
            username_input,
            password_input,
            title_input,
            proxy_input,
            interface_select,
            color_scheme_select,
            language_select,
            save_debounce_gen,
            config_dirty,
            _subscriptions: subs,
        }
    }

    #[cfg_attr(windows, allow(dead_code))]
    pub fn sync_to_shared(&self) {
        if let Ok(mut snap) = self.shared.lock() {
            snap.config = self.config.clone();
            snap.locale = self.locale;
            snap.is_autostart_launch = self.is_autostart_launch;
            snap.engine_status = self.engine_status.clone();
            snap.engine_downloading = self.engine_downloading;
            snap.engine_progress = self.engine_progress;
            snap.server_status = self.server_status.clone();
            snap.server_urls = self.server_urls.clone();
            snap.server_loading = self.server_loading;
            snap.qr_images = self.qr_images.clone();
            snap.qr_request_id = self.qr_request_id;
            snap.logs = self.logs.clone();
            snap.next_log_id = self.next_log_id;
            snap.autostart_enabled = self.autostart_enabled;
            snap.has_update = self.has_update;
            snap.available_update = self.available_update.clone();
            snap.checking_update = self.checking_update;
            snap.update_downloading = self.update_downloading;
            snap.update_progress = self.update_progress;
            snap.save_debounce_gen = self.save_debounce_gen;
            snap.config_dirty = self.config_dirty;
        }
    }

    fn destroy_tray(&self) {
        self.tray.borrow_mut().take();
    }

    fn release_instance_guard(&self) {
        self.instance_guard.borrow_mut().take();
    }

    fn spawn_check_engine(&self) {
        spawn_check_engine(
            self.core_state.clone(),
            self.runtime.clone(),
            self.tx.clone(),
        );
    }

    pub fn handle_msg(&mut self, msg: UiMsg, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match msg {
            UiMsg::ShowWindow(activation_token) => {
                show_window(self.window_hwnd, window, activation_token.as_deref());
            }
            UiMsg::QuitApp => {
                self.flush_pending_save();
                self.is_quitting.store(true, Ordering::SeqCst);
                self.destroy_tray();
                let _ = self.core_state.kill_child();
                self.release_instance_guard();
                cx.quit();
                return true;
            }
            UiMsg::CoreEvent(event) => match event {
                AppEvent::EngineDownloadProgress(pct) => {
                    self.engine_progress = pct.clamp(0.0, 100.0);
                    cx.notify();
                }
                AppEvent::UpdateDownloadProgress { downloaded, total } => {
                    if total > 0 {
                        self.update_progress =
                            ((downloaded as f64 / total as f64) * 100.0).min(99.9);
                    }
                    cx.notify();
                }
                AppEvent::ServerStarted(urls) => {
                    self.push_log(format!("Server event: {:?}", urls));
                    cx.notify();
                }
                AppEvent::ServerStopped => {
                    cx.notify();
                }
                AppEvent::ServerProcessEnded(pid) => {
                    if self.server_status.running
                        && self.server_status.pid == Some(pid)
                        && self.core_state.reap_exited_child(pid)
                    {
                        self.server_status = ServerStatus {
                            running: false,
                            pid: None,
                            url: None,
                            urls: Vec::new(),
                            port: None,
                        };
                        self.server_urls.clear();
                        self.url_scroll_handle.set_offset(point(px(0.0), px(0.0)));
                        self.qr_images.clear();
                        self.qr_request_id = self.qr_request_id.wrapping_add(1);
                        self.hovered_url_idx = None;
                        let msg = text(self.locale, "messages.serviceExitedUnexpectedly");
                        self.push_log(msg.to_string());
                        window.push_notification((NotificationType::Warning, msg), cx);
                        cx.notify();
                    }
                }
                AppEvent::ServerLogBatch(batch) => {
                    self.push_logs(batch);
                    cx.notify();
                }
            },
            UiMsg::EngineChecked(result) => match result {
                Ok(status) => {
                    let was_autostart = self.is_autostart_launch;
                    self.is_autostart_launch = false;
                    self.engine_status = status;
                    if !self.engine_status.exists && !was_autostart {
                        window.push_notification(
                            (
                                NotificationType::Info,
                                text(self.locale, "messages.engineNotInstalledInfo"),
                            ),
                            cx,
                        );
                    } else if was_autostart && self.engine_status.exists {
                        self.start_server_action(true, window, cx);
                    }
                    cx.notify();
                }
                Err(e) => {
                    self.push_log(format!("Check engine failed: {e}"));
                    cx.notify();
                }
            },
            UiMsg::EngineDownloaded(result) => {
                self.engine_downloading = false;
                match result {
                    Ok(msg) => {
                        self.engine_progress = 100.0;
                        let notice = match self.locale {
                            Locale::ZhCn => format!("引擎下载成功：{msg}"),
                            Locale::En => format!("Engine downloaded: {msg}"),
                        };
                        window.push_notification((NotificationType::Success, notice), cx);
                        self.spawn_check_engine();
                    }
                    Err(e) => {
                        let translated = translate_update_error(self.locale, &e);
                        let notice = if translated != e {
                            translated
                        } else {
                            match self.locale {
                                Locale::ZhCn => format!("下载失败: {e}"),
                                Locale::En => format!("Download failed: {e}"),
                            }
                        };
                        window.push_notification((NotificationType::Error, notice), cx);
                    }
                }
                cx.notify();
            }
            UiMsg::ServerStartFinished {
                silent,
                path,
                result,
            } => {
                self.server_loading = false;
                match result {
                    Ok(status) => {
                        let urls = if !status.urls.is_empty() {
                            status.urls.clone()
                        } else {
                            status.url.clone().into_iter().collect()
                        };
                        self.server_status = status;
                        self.server_urls = urls.clone();
                        self.hovered_url_idx = None;
                        self.url_scroll_handle.set_offset(point(px(0.0), px(0.0)));
                        if add_path_history(&mut self.config, &path) {
                            self.save_config_now();
                        }
                        if !urls.is_empty() {
                            let joined = urls.join(", ");
                            self.push_log(match self.locale {
                                Locale::ZhCn => format!("服务已启动: {joined}"),
                                Locale::En => format!("Service started: {joined}"),
                            });
                            if !silent {
                                let notice = match self.locale {
                                    Locale::ZhCn => "服务已启动",
                                    Locale::En => "Service started",
                                };
                                window.push_notification((NotificationType::Success, notice), cx);
                            }
                            self.spawn_generate_qr_codes(urls);
                        }
                    }
                    Err(e) => {
                        self.push_log(match self.locale {
                            Locale::ZhCn => format!("启动失败: {e}"),
                            Locale::En => format!("Start failed: {e}"),
                        });
                        if !silent {
                            let notice = match self.locale {
                                Locale::ZhCn => format!("启动失败: {e}"),
                                Locale::En => format!("Start failed: {e}"),
                            };
                            window.push_notification((NotificationType::Error, notice), cx);
                        }
                    }
                }
                cx.notify();
            }
            UiMsg::ServerStopFinished(result) => {
                self.server_loading = false;
                match result {
                    Ok(()) => {
                        self.server_status = ServerStatus {
                            running: false,
                            pid: None,
                            url: None,
                            urls: Vec::new(),
                            port: None,
                        };
                        self.server_urls.clear();
                        self.url_scroll_handle.set_offset(point(px(0.0), px(0.0)));
                        self.qr_images.clear();
                        self.qr_request_id = self.qr_request_id.wrapping_add(1);
                        self.hovered_url_idx = None;
                        let msg = text(self.locale, "messages.serviceStopped");
                        self.push_log(msg.to_string());
                        window.push_notification((NotificationType::Info, msg), cx);
                    }
                    Err(e) => {
                        let notice = match self.locale {
                            Locale::ZhCn => format!("停止失败: {e}"),
                            Locale::En => format!("Stop failed: {e}"),
                        };
                        window.push_notification((NotificationType::Error, notice), cx);
                    }
                }
                cx.notify();
            }
            UiMsg::QrGenerated { request_id, images } => {
                if request_id == self.qr_request_id {
                    self.qr_images = images;
                    cx.notify();
                }
            }
            UiMsg::FolderPicked(Some(path)) => {
                self.config.path = path.clone();
                add_path_history(&mut self.config, &path);
                self.save_config_now();
                cx.notify();
            }
            UiMsg::FolderPicked(None) => {}
            UiMsg::UpdateChecked { silent, result } => {
                self.checking_update = false;
                match result {
                    Ok(Some(update)) => {
                        self.has_update = true;
                        let ver = update.version.clone();
                        self.available_update = Some(update.clone());
                        if !silent {
                            self.push_log(match self.locale {
                                Locale::ZhCn => format!("发现新版本 v{ver}"),
                                Locale::En => format!("New version v{ver} found"),
                            });
                            if get_package_type() == PackageType::Deb {
                                self.deb_update_prompt_open = true;
                            } else {
                                self.start_install_update(update, window, cx);
                            }
                        }
                    }
                    Ok(None) => {
                        self.has_update = false;
                        self.available_update = None;
                        if !silent {
                            window.push_notification(
                                (
                                    NotificationType::Info,
                                    text(self.locale, "update.alreadyLatest"),
                                ),
                                cx,
                            );
                        }
                    }
                    Err(e) => {
                        if !silent {
                            let translated = translate_update_error(self.locale, &e);
                            let notice = match self.locale {
                                Locale::ZhCn => format!("检查更新失败: {translated}"),
                                Locale::En => format!("Failed to check updates: {translated}"),
                            };
                            self.push_log(notice.clone());
                            window.push_notification((NotificationType::Error, notice), cx);
                        }
                    }
                }
                cx.notify();
            }
            UiMsg::UpdateInstallFinished(result) => {
                self.update_downloading = false;
                match result {
                    Ok(InstallOutcome::ExitImmediately) => {
                        self.flush_pending_save();
                        self.update_progress = 100.0;
                        self.push_log(text(self.locale, "update.downloadFinished").to_string());
                        self.is_quitting.store(true, Ordering::SeqCst);
                        self.destroy_tray();
                        let _ = self.core_state.kill_child();
                        self.release_instance_guard();
                        std::process::exit(0);
                    }
                    Ok(InstallOutcome::RelaunchPath(path)) => {
                        self.flush_pending_save();
                        self.update_progress = 100.0;
                        window.push_notification(
                            (
                                NotificationType::Success,
                                text(self.locale, "update.updateComplete"),
                            ),
                            cx,
                        );
                        self.is_quitting.store(true, Ordering::SeqCst);
                        self.destroy_tray();
                        let _ = self.core_state.kill_child();
                        self.release_instance_guard();
                        if let Err(e) = std::process::Command::new(&path).spawn() {
                            log::error!("启动新版应用失败: {e}");
                        }
                        std::process::exit(0);
                    }
                    Err(e) => {
                        let translated = translate_update_error(self.locale, &e);
                        let notice = match self.locale {
                            Locale::ZhCn => format!("更新失败: {translated}"),
                            Locale::En => format!("Update failed: {translated}"),
                        };
                        self.push_log(notice.clone());
                        window.push_notification((NotificationType::Error, notice), cx);
                    }
                }
                cx.notify();
            }
            UiMsg::AutostartUpdated(result) => {
                self.autostart_busy = false;
                match result {
                    Ok(enabled) => {
                        self.autostart_enabled = enabled;
                        if !enabled && self.config.silent_start {
                            self.config.silent_start = false;
                            self.schedule_save(cx);
                        }
                    }
                    Err(e) => {
                        log::warn!("设置开机自启失败: {e}");
                        window.push_notification(
                            (
                                NotificationType::Error,
                                text(self.locale, "settings.autostartFailed"),
                            ),
                            cx,
                        );
                    }
                }
                cx.notify();
            }
            UiMsg::ClearCopyBadge { idx, token } => {
                if self.copy_timers.get(&idx).copied() == Some(token) {
                    self.copy_success.remove(&idx);
                    cx.notify();
                }
            }
            UiMsg::DebouncedSave(gen) => {
                if gen == self.save_debounce_gen {
                    self.save_config_now();
                }
            }
        }
        false
    }

    fn push_log(&mut self, line: String) {
        self.push_logs(vec![line]);
    }

    fn push_logs(&mut self, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        for line in lines {
            self.logs.push(LogEntry {
                id: self.next_log_id,
                text: line,
            });
            self.next_log_id += 1;
        }
        if self.logs.len() > MAX_LOG_LINES {
            let drain = self.logs.len() - MAX_LOG_LINES;
            self.logs.drain(0..drain);
        }
        self.log_scroll_handle.scroll_to_bottom();
    }

    pub fn clear_logs(&mut self, cx: &mut Context<Self>) {
        self.logs.clear();
        cx.notify();
    }

    pub fn copy_logs(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.logs.is_empty() {
            return;
        }
        let content = self
            .logs
            .iter()
            .map(|entry| entry.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        cx.write_to_clipboard(ClipboardItem::new_string(content));
        window.push_notification(
            (
                NotificationType::Success,
                text(self.locale, "messages.logsCopied"),
            ),
            cx,
        );
    }

    pub fn schedule_save(&mut self, cx: &mut Context<Self>) {
        self.config_dirty = true;
        self.save_debounce_gen = self.save_debounce_gen.wrapping_add(1);
        let gen = self.save_debounce_gen;
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let _ = tx.send(UiMsg::DebouncedSave(gen)).await;
        });
        let _ = cx;
    }

    pub fn save_config_now(&mut self) {
        self.config_dirty = false;
        self.save_debounce_gen = self.save_debounce_gen.wrapping_add(1);
        if let Err(e) = save_config(&self.config) {
            log::error!("保存配置失败: {e}");
        }
    }

    pub fn flush_pending_save(&mut self) {
        if self.config_dirty {
            self.save_config_now();
        }
    }

    pub fn start_server_action(
        &mut self,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 启动前同步端口输入框未失焦的编辑内容
        let raw_port = self.port_input.read(cx).value();
        match raw_port.trim().parse::<u16>().ok().filter(|&p| p >= 1) {
            Some(port) => {
                if self.config.port != port {
                    self.config.port = port;
                    self.save_config_now();
                }
                let canonical = port.to_string();
                if raw_port.as_ref() != canonical {
                    self.port_input
                        .update(cx, |s, cx| s.set_value(canonical, window, cx));
                }
            }
            None => {
                let fallback = self.config.port.to_string();
                self.port_input
                    .update(cx, |s, cx| s.set_value(fallback, window, cx));
            }
        }

        if self.config.path.is_empty() {
            if !silent {
                window.push_notification(
                    (
                        NotificationType::Warning,
                        text(self.locale, "messages.selectFolderFirst"),
                    ),
                    cx,
                );
            }
            return;
        }
        if !self.engine_status.exists {
            if !silent {
                window.push_notification(
                    (
                        NotificationType::Warning,
                        text(self.locale, "messages.downloadEngineFirst"),
                    ),
                    cx,
                );
            }
            return;
        }

        self.server_loading = true;
        self.push_log(text(self.locale, "messages.startingService").to_string());
        cx.notify();

        let cfg = self.config.clone();
        spawn_start_server_bg(&self.runtime, &self.core_state, &self.tx, cfg, silent);
    }

    pub fn stop_server_action(&mut self, cx: &mut Context<Self>) {
        self.server_loading = true;
        self.push_log(text(self.locale, "messages.stoppingService").to_string());
        cx.notify();

        let state = self.core_state.clone();
        let ui_tx = self.tx.clone();
        let (core_tx, core_rx) = std::sync::mpsc::channel();
        spawn_core_event_bridge(core_rx, ui_tx.clone());

        self.runtime.spawn(async move {
            let result = stop_server(&state, Some(&core_tx));
            let _ = ui_tx.send(UiMsg::ServerStopFinished(result)).await;
        });
    }

    pub fn download_engine_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.engine_downloading || self.server_status.running {
            return;
        }
        self.engine_downloading = true;
        self.engine_progress = 0.0;
        window.push_notification(
            (
                NotificationType::Info,
                text(self.locale, "messages.startDownloadEngine"),
            ),
            cx,
        );
        cx.notify();

        let state = self.core_state.clone();
        let ui_tx = self.tx.clone();
        let (core_tx, core_rx) = std::sync::mpsc::channel();
        spawn_core_event_bridge(core_rx, ui_tx.clone());

        self.runtime.spawn(async move {
            let result = download_engine(&state, Some(core_tx)).await;
            let _ = ui_tx.send(UiMsg::EngineDownloaded(result)).await;
        });
    }

    fn spawn_generate_qr_codes(&mut self, urls: Vec<String>) {
        self.qr_request_id = self.qr_request_id.wrapping_add(1);
        let request_id = self.qr_request_id;
        spawn_generate_qr_codes_bg(&self.runtime, &self.tx, request_id, urls);
    }

    pub fn pick_folder(&mut self, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new()
                .pick_folder()
                .map(|p| p.to_string_lossy().to_string());
            let _ = tx.send_blocking(UiMsg::FolderPicked(picked));
        });
        let _ = cx;
    }

    pub fn select_history_path(&mut self, path: &str, cx: &mut Context<Self>) {
        self.path_history_open = false;
        self.config.path = path.to_string();
        add_path_history(&mut self.config, path);
        self.save_config_now();
        cx.notify();
    }

    pub fn remove_history_path(&mut self, path: &str, cx: &mut Context<Self>) {
        if remove_path_history(&mut self.config, path) {
            self.save_config_now();
        }
        if self.config.path_history.is_empty() {
            self.path_history_open = false;
        }
        cx.notify();
    }

    pub fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_dark = !self.is_dark;
        self.config.theme = if self.is_dark { "dark" } else { "light" }.into();
        ui::theme::apply_app_theme(self.is_dark, Some(window), cx);
        self.schedule_save(cx);
        cx.notify();
    }

    fn on_language_change(
        &mut self,
        lang_value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.config.language = lang_value.to_string();
        self.locale = resolve_locale(&self.config.language);
        self.schedule_save(cx);

        if let Some(ref tray) = *self.tray.borrow() {
            tray.update_texts(
                text(self.locale, "tray.show"),
                text(self.locale, "tray.quit"),
            );
        }

        // 同步输入框 placeholder 文案
        let username_ph = text(self.locale, "config.usernamePlaceholder");
        self.username_input.update(cx, |s, cx| {
            s.set_placeholder(username_ph, window, cx);
        });
        let password_ph = text(self.locale, "config.passwordPlaceholder");
        self.password_input.update(cx, |s, cx| {
            s.set_placeholder(password_ph, window, cx);
        });
        let proxy_ph = text(self.locale, "config.proxyPlaceholder");
        self.proxy_input.update(cx, |s, cx| {
            s.set_placeholder(proxy_ph, window, cx);
        });

        // 同步下拉选项文案
        let iface_items = interface_options(self.locale, &self.config.interfaces);
        let iface_idx = index_of_option(&iface_items, &self.config.interfaces);
        self.interface_select.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(iface_items), window, cx);
            s.set_selected_index(iface_idx, window, cx);
        });

        let color_items = color_scheme_options(self.locale);
        let color_idx = index_of_option(&color_items, &self.config.color_scheme);
        self.color_scheme_select.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(color_items), window, cx);
            s.set_selected_index(color_idx, window, cx);
        });

        let lang_items = language_options(self.locale);
        let lang_idx = index_of_option(&lang_items, &self.config.language);
        self.language_select.update(cx, |s, cx| {
            s.set_items(SearchableVec::new(lang_items), window, cx);
            s.set_selected_index(lang_idx, window, cx);
        });

        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.path_history_open = false;
        self.settings_open = true;
        self.licenses_open = false;
        self.selected_license_idx = 0;
        self.autostart_enabled = autostart::is_enabled().unwrap_or(false);
        cx.notify();
    }

    pub fn set_hovered_feature(
        &mut self,
        hovered: bool,
        key: &'static str,
        cx: &mut Context<Self>,
    ) {
        if hovered {
            self.hovered_feature = Some(key);
        } else if self.hovered_feature == Some(key) {
            self.hovered_feature = None;
        }
        cx.notify();
    }

    pub fn set_autostart_action(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.autostart_busy = true;
        cx.notify();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = if enabled {
                autostart::enable()
            } else {
                autostart::disable()
            }
            .and_then(|()| autostart::is_enabled());
            let _ = tx.send_blocking(UiMsg::AutostartUpdated(res));
        });
    }

    pub fn copy_url(&mut self, url: &str, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(url.to_string()));
        self.copy_success.insert(idx);
        let token = self.copy_timers.get(&idx).copied().unwrap_or(0) + 1;
        self.copy_timers.insert(idx, token);
        window.push_notification(
            (
                NotificationType::Success,
                text(self.locale, "messages.linkCopied"),
            ),
            cx,
        );
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let _ = tx.send(UiMsg::ClearCopyBadge { idx, token }).await;
        });
        cx.notify();
    }

    pub fn open_external_url(&self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = open::that(url) {
            let notice = match self.locale {
                Locale::ZhCn => format!("调用浏览器失败: {e}"),
                Locale::En => format!("Failed to open URL: {e}"),
            };
            window.push_notification((NotificationType::Error, notice), cx);
        }
    }

    pub fn check_or_install_update_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.checking_update || self.update_downloading {
            return;
        }
        self.flush_pending_save();
        if let Some(update) = self.available_update.clone() {
            if get_package_type() == PackageType::Deb {
                self.deb_update_prompt_open = true;
                cx.notify();
                return;
            }
            self.start_install_update(update, window, cx);
            return;
        }
        self.checking_update = true;
        self.push_log(text(self.locale, "update.checking").to_string());
        cx.notify();
        spawn_check_update(self.runtime.clone(), self.tx.clone(), false);
    }

    fn start_install_update(
        &mut self,
        update: AvailableUpdate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_downloading = true;
        self.update_progress = 0.0;
        let notice = match self.locale {
            Locale::ZhCn => format!("发现新版本 v{}，正在下载并安装...", update.version),
            Locale::En => format!("Downloading update v{}...", update.version),
        };
        window.push_notification((NotificationType::Info, notice), cx);
        cx.notify();

        let ui_tx = self.tx.clone();
        let (core_tx, core_rx) = std::sync::mpsc::channel();
        spawn_core_event_bridge(core_rx, ui_tx.clone());

        self.runtime.spawn(async move {
            let result = download_and_install_update(&update, Some(core_tx)).await;
            let _ = ui_tx.send(UiMsg::UpdateInstallFinished(result)).await;
        });
    }
}

impl Render for MiniserveApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = ui::theme::Palette::for_mode(self.is_dark);
        let has_overlay = self.path_history_open;
        let show_csd_titlebar =
            should_render_csd_titlebar(cfg!(target_os = "linux"), window.window_decorations());
        let radii = gpui_kit::component::window_corner_radii(window, cx);

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.app_bg)
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    let mut changed = false;
                    if this.deb_update_prompt_open {
                        this.deb_update_prompt_open = false;
                        changed = true;
                    } else if this.licenses_open {
                        this.licenses_open = false;
                        changed = true;
                    } else if this.settings_open {
                        this.settings_open = false;
                        this.licenses_open = false;
                        changed = true;
                    } else if this.path_history_open {
                        this.path_history_open = false;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }
            }))
            .when(has_overlay, |el| {
                el.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.path_history_open = false;
                        cx.notify();
                    }),
                )
            })
            .when(show_csd_titlebar, |el| {
                el.child(ui::header::render_csd_titlebar(self))
            })
            .child(ui::header::render_header(self, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .overflow_hidden()
                    .child(ui::config_panel::render_config_panel(
                        self,
                        radii.bottom_left,
                        cx,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .px(px(16.0))
                            .py(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .overflow_hidden()
                            .child(ui::status_card::render_status_card(self, cx))
                            .child(ui::log_panel::render_log_panel(self, cx)),
                    ),
            )
            .when(self.settings_open && !self.licenses_open, |el| {
                el.child(ui::settings_modal::render_settings_modal(self, cx))
            })
            .when(self.settings_open && self.licenses_open, |el| {
                el.child(ui::licenses::render_licenses_modal(self, cx))
            })
            .when(self.deb_update_prompt_open, |el| {
                el.child(ui::settings_modal::render_deb_update_modal(self, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use miniserve_core::config::ServerConfig;
    use miniserve_core::i18n::{text, Locale};
    use miniserve_core::state::{AppEvent, AppState, EngineStatus, ServerStatus};

    use super::{
        handle_headless_msg, interface_options, SharedAppSnapshot, SharedInstanceGuard, SharedTray,
        UiMsg,
    };

    fn test_runtime() -> Arc<tokio::runtime::Runtime> {
        Arc::new(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap(),
        )
    }

    #[test]
    fn test_should_render_csd_titlebar() {
        use gpui_kit::{Decorations, Tiling};

        assert!(super::should_render_csd_titlebar(
            true,
            Decorations::Client {
                tiling: Tiling::default(),
            },
        ));
        assert!(super::should_render_csd_titlebar(
            true,
            Decorations::Client {
                tiling: Tiling::tiled(),
            },
        ));
        assert!(!super::should_render_csd_titlebar(
            true,
            Decorations::Server,
        ));
        assert!(!super::should_render_csd_titlebar(
            false,
            Decorations::Client {
                tiling: Tiling::default(),
            },
        ));
        assert!(!super::should_render_csd_titlebar(
            false,
            Decorations::Server,
        ));
    }

    #[test]
    fn test_interface_options_preserves_custom_ip() {
        let defaults = interface_options(Locale::En, "::");
        assert_eq!(defaults.len(), 2);

        let custom = interface_options(Locale::En, "192.168.1.10");
        assert_eq!(custom.len(), 3);
        assert_eq!(custom[2].value.as_ref(), "192.168.1.10");
    }

    #[test]
    fn test_headless_engine_checked_updates_snapshot() {
        let shared = Arc::new(Mutex::new(SharedAppSnapshot::new(
            ServerConfig::default(),
            Locale::En,
            false,
            false,
        )));
        let core_state = Arc::new(AppState::default());
        let runtime = test_runtime();
        let (tx, _rx) = async_channel::unbounded();
        let tray: SharedTray = Rc::new(RefCell::new(None));
        let instance_guard: SharedInstanceGuard = Rc::new(RefCell::new(None));

        let status = EngineStatus {
            exists: true,
            version: Some("miniserve 0.30.0".into()),
            path: "/usr/bin/miniserve".into(),
        };
        handle_headless_msg(
            UiMsg::EngineChecked(Ok(status)),
            &shared,
            &core_state,
            &runtime,
            &tx,
            &tray,
            &instance_guard,
        );

        let snap = shared.lock().unwrap();
        assert!(snap.engine_status.exists);
        assert_eq!(
            snap.engine_status.version.as_deref(),
            Some("miniserve 0.30.0")
        );
    }

    #[test]
    fn test_headless_server_process_ended_ignores_mismatched_pid() {
        let shared = Arc::new(Mutex::new(SharedAppSnapshot::new(
            ServerConfig::default(),
            Locale::En,
            false,
            false,
        )));
        {
            let mut snap = shared.lock().unwrap();
            snap.server_status = ServerStatus {
                running: true,
                pid: Some(42),
                url: Some("http://127.0.0.1:8080".into()),
                urls: vec!["http://127.0.0.1:8080".into()],
                port: Some(8080),
            };
            snap.server_urls = vec!["http://127.0.0.1:8080".into()];
        }
        let core_state = Arc::new(AppState::default());
        let runtime = test_runtime();
        let (tx, _rx) = async_channel::unbounded();
        let tray: SharedTray = Rc::new(RefCell::new(None));
        let instance_guard: SharedInstanceGuard = Rc::new(RefCell::new(None));

        handle_headless_msg(
            UiMsg::CoreEvent(AppEvent::ServerProcessEnded(99)),
            &shared,
            &core_state,
            &runtime,
            &tx,
            &tray,
            &instance_guard,
        );

        let snap = shared.lock().unwrap();
        assert!(snap.server_status.running);
        assert_eq!(snap.server_urls.len(), 1);
    }

    #[test]
    fn test_headless_server_process_ended_clears_exited_child() {
        let shared = Arc::new(Mutex::new(SharedAppSnapshot::new(
            ServerConfig::default(),
            Locale::En,
            false,
            false,
        )));
        let core_state = Arc::new(AppState::default());

        #[cfg(windows)]
        let mut cmd = std::process::Command::new("cmd");
        #[cfg(windows)]
        cmd.args(["/C", "exit", "0"]);
        #[cfg(not(windows))]
        let mut cmd = std::process::Command::new("sh");
        #[cfg(not(windows))]
        cmd.args(["-c", "exit 0"]);

        let mut child = cmd.spawn().expect("spawn short-lived process");
        let pid = child.id();
        let _ = child.wait();
        *core_state.child.lock().unwrap() = Some(child);
        *core_state.server_url.lock().unwrap() = Some("http://127.0.0.1:8080".into());

        {
            let mut snap = shared.lock().unwrap();
            snap.server_status = ServerStatus {
                running: true,
                pid: Some(pid),
                url: Some("http://127.0.0.1:8080".into()),
                urls: vec!["http://127.0.0.1:8080".into()],
                port: Some(8080),
            };
            snap.server_urls = vec!["http://127.0.0.1:8080".into()];
        }

        let runtime = test_runtime();
        let (tx, _rx) = async_channel::unbounded();
        let tray: SharedTray = Rc::new(RefCell::new(None));
        let instance_guard: SharedInstanceGuard = Rc::new(RefCell::new(None));

        handle_headless_msg(
            UiMsg::CoreEvent(AppEvent::ServerProcessEnded(pid)),
            &shared,
            &core_state,
            &runtime,
            &tx,
            &tray,
            &instance_guard,
        );

        let snap = shared.lock().unwrap();
        assert!(!snap.server_status.running);
        assert!(snap.server_urls.is_empty());
        assert!(snap
            .logs
            .iter()
            .any(|l| l.text == text(Locale::En, "messages.serviceExitedUnexpectedly")));
    }

    #[test]
    fn test_headless_debounced_save_respects_generation() {
        let shared = Arc::new(Mutex::new(SharedAppSnapshot::new(
            ServerConfig::default(),
            Locale::En,
            false,
            false,
        )));
        {
            let mut snap = shared.lock().unwrap();
            snap.save_debounce_gen = 5;
            snap.config_dirty = true;
        }
        let core_state = Arc::new(AppState::default());
        let runtime = test_runtime();
        let (tx, _rx) = async_channel::unbounded();
        let tray: SharedTray = Rc::new(RefCell::new(None));
        let instance_guard: SharedInstanceGuard = Rc::new(RefCell::new(None));

        // 过期代际不会清除 dirty 标志
        handle_headless_msg(
            UiMsg::DebouncedSave(4),
            &shared,
            &core_state,
            &runtime,
            &tx,
            &tray,
            &instance_guard,
        );
        assert!(shared.lock().unwrap().config_dirty);
    }
}

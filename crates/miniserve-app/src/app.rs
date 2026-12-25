use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::notification::NotificationType;
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{IndexPath, Theme, ThemeMode, WindowExt};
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
use crate::tray::TrayController;
use crate::ui;
use crate::window_ctrl::{extract_hwnd, hide_window, show_window};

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
    ShowWindow,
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
    ClearCopyBadge(usize),
    DebouncedSave(u64),
}

pub struct MiniserveApp {
    pub core_state: Arc<AppState>,
    pub runtime: Arc<tokio::runtime::Runtime>,
    pub tx: Sender<UiMsg>,
    pub is_quitting: Arc<AtomicBool>,
    pub window_hwnd: Option<isize>,
    pub tray: Option<TrayController>,
    pub app_icon: Option<Arc<Image>>,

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
    pub copy_success: HashSet<usize>,
    copy_timers: std::collections::HashMap<usize, u64>,

    pub logs: Vec<LogEntry>,
    next_log_id: u64,
    pub log_scroll_handle: ScrollHandle,

    pub menu_open: bool,
    pub path_history_open: bool,
    pub settings_open: bool,
    pub about_open: bool,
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
    _subscriptions: Vec<Subscription>,
    _msg_task: Task<()>,
}

fn interface_options(locale: Locale) -> Vec<SelectOption> {
    vec![
        SelectOption::new(text(locale, "config.interfaceAll"), "::"),
        SelectOption::new(text(locale, "config.interfaceLocal"), "127.0.0.1"),
    ]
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
        config: ServerConfig,
        core_state: Arc<AppState>,
        runtime: Arc<tokio::runtime::Runtime>,
        tx: Sender<UiMsg>,
        rx: Receiver<UiMsg>,
        is_autostart_launch: bool,
        is_quitting: Arc<AtomicBool>,
    ) -> Self {
        let locale = resolve_locale(&config.language);
        let is_dark = match config.theme.as_str() {
            "dark" => true,
            "system" => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
            _ => false,
        };
        Theme::change(
            if is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(window),
            cx,
        );

        let window_hwnd = extract_hwnd(window);
        let app_icon = Some(Arc::new(Image::from_bytes(
            ImageFormat::Png,
            APP_ICON_PNG.to_vec(),
        )));

        // 初始化系统托盘
        let tx_show = tx.clone();
        let tx_quit = tx.clone();
        let tray = match TrayController::new(
            text(locale, "tray.show"),
            text(locale, "tray.quit"),
            move || {
                let _ = tx_show.send_blocking(UiMsg::ShowWindow);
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

        // 拦截窗口关闭事件：非退出状态时隐藏到托盘
        let is_quitting_close = is_quitting.clone();
        let core_state_close = core_state.clone();
        window.on_window_should_close(cx, move |window, _cx| {
            if is_quitting_close.load(Ordering::SeqCst) {
                let _ = core_state_close.kill_child();
                true
            } else {
                hide_window(extract_hwnd(window));
                false
            }
        });

        // 创建表单状态
        let port_input =
            cx.new(|cx| InputState::new(window, cx).default_value(config.port.to_string()));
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

        let iface_items = interface_options(locale);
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
        subs.push(
            cx.subscribe(&port_input, |this, state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let raw = state.read(cx).value();
                    if let Ok(port) = raw.trim().parse::<u16>() {
                        if port >= 1 {
                            this.config.port = port;
                            this.schedule_save(cx);
                        }
                    }
                }
            }),
        );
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

        // 后台消息消费循环（事件驱动，无轮询开销）
        let msg_task = cx.spawn_in(window, async move |view, cx| {
            while let Ok(msg) = rx.recv().await {
                let should_stop = view
                    .update_in(cx, |this, window, cx| this.handle_msg(msg, window, cx))
                    .unwrap_or(true);
                if should_stop {
                    break;
                }
            }
        });

        let autostart_enabled = autostart::is_enabled().unwrap_or(false);

        let app = Self {
            core_state,
            runtime,
            tx,
            is_quitting,
            window_hwnd,
            tray,
            app_icon,
            config,
            locale,
            is_dark,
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
            hovered_url_idx: None,
            copy_success: HashSet::new(),
            copy_timers: std::collections::HashMap::new(),
            logs: Vec::new(),
            next_log_id: 1,
            log_scroll_handle: ScrollHandle::new(),
            menu_open: false,
            path_history_open: false,
            settings_open: false,
            about_open: false,
            deb_update_prompt_open: false,
            hovered_feature: None,
            autostart_enabled,
            autostart_busy: false,
            has_update: false,
            available_update: None,
            checking_update: false,
            update_downloading: false,
            update_progress: 0.0,
            port_input,
            username_input,
            password_input,
            title_input,
            proxy_input,
            interface_select,
            color_scheme_select,
            language_select,
            save_debounce_gen: 0,
            _subscriptions: subs,
            _msg_task: msg_task,
        };

        // 初始化异步探测：引擎状态 + 静默检查更新
        app.spawn_check_engine();
        app.spawn_check_update(true);

        app
    }

    fn spawn_check_engine(&self) {
        let state = self.core_state.clone();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            let result = get_engine_status(&state).await;
            let _ = tx.send(UiMsg::EngineChecked(result)).await;
        });
    }

    fn spawn_check_update(&self, silent: bool) {
        let tx = self.tx.clone();
        let version = env!("CARGO_PKG_VERSION").to_string();
        self.runtime.spawn(async move {
            let result = check_for_update(&version).await;
            let _ = tx.send(UiMsg::UpdateChecked { silent, result }).await;
        });
    }

    fn handle_msg(&mut self, msg: UiMsg, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match msg {
            UiMsg::ShowWindow => {
                show_window(self.window_hwnd, window);
            }
            UiMsg::QuitApp => {
                self.is_quitting.store(true, Ordering::SeqCst);
                let _ = self.core_state.kill_child();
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
                        let notice = match self.locale {
                            Locale::ZhCn => format!("下载失败: {e}"),
                            Locale::En => format!("Download failed: {e}"),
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
                        self.update_progress = 100.0;
                        self.push_log(text(self.locale, "update.downloadFinished").to_string());
                        self.is_quitting.store(true, Ordering::SeqCst);
                        let _ = self.core_state.kill_child();
                        std::process::exit(0);
                    }
                    Ok(InstallOutcome::RestartRequired) => {
                        self.update_progress = 100.0;
                        window.push_notification(
                            (
                                NotificationType::Success,
                                text(self.locale, "update.updateComplete"),
                            ),
                            cx,
                        );
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe).spawn();
                        }
                        self.is_quitting.store(true, Ordering::SeqCst);
                        let _ = self.core_state.kill_child();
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
            UiMsg::ClearCopyBadge(idx) => {
                self.copy_success.remove(&idx);
                cx.notify();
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

    pub fn schedule_save(&mut self, cx: &mut Context<Self>) {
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
        self.save_debounce_gen = self.save_debounce_gen.wrapping_add(1);
        if let Err(e) = save_config(&self.config) {
            log::error!("保存配置失败: {e}");
        }
    }

    pub fn start_server_action(
        &mut self,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        let target_path = cfg.path.clone();
        let state = self.core_state.clone();
        let ui_tx = self.tx.clone();
        let (core_tx, core_rx) = std::sync::mpsc::channel();
        spawn_core_event_bridge(core_rx, ui_tx.clone());

        self.runtime.spawn(async move {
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
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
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
        Theme::change(
            if self.is_dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(window),
            cx,
        );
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

        if let Some(ref tray) = self.tray {
            tray.update_texts(
                text(self.locale, "tray.show"),
                text(self.locale, "tray.quit"),
            );
        }

        // 同步下拉选项文案
        let iface_items = interface_options(self.locale);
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
        self.menu_open = false;
        self.about_open = false;
        self.settings_open = true;
        self.autostart_enabled = autostart::is_enabled().unwrap_or(false);
        cx.notify();
    }

    pub fn open_about(&mut self, cx: &mut Context<Self>) {
        self.menu_open = false;
        self.settings_open = false;
        self.about_open = true;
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
            let _ = tx.send(UiMsg::ClearCopyBadge(idx)).await;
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
        self.spawn_check_update(false);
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_bg = if self.is_dark {
            rgb(0x080c14)
        } else {
            rgb(0xfafafa)
        };
        let has_overlay = self.menu_open || self.path_history_open;

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(app_bg)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    let mut changed = false;
                    if this.deb_update_prompt_open {
                        this.deb_update_prompt_open = false;
                        changed = true;
                    } else if this.settings_open {
                        this.settings_open = false;
                        changed = true;
                    } else if this.about_open {
                        this.about_open = false;
                        changed = true;
                    } else if this.menu_open || this.path_history_open {
                        this.menu_open = false;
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
                        this.menu_open = false;
                        this.path_history_open = false;
                        cx.notify();
                    }),
                )
            })
            .child(ui::header::render_header(self, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .overflow_hidden()
                    .child(ui::config_panel::render_config_panel(self, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .overflow_hidden()
                            .child(ui::status_card::render_status_card(self, cx))
                            .child(ui::log_panel::render_log_panel(self, cx)),
                    ),
            )
            .when(self.settings_open, |el| {
                el.child(ui::settings_modal::render_settings_modal(self, cx))
            })
            .when(self.about_open, |el| {
                el.child(ui::about_modal::render_about_modal(self, cx))
            })
            .when(self.deb_update_prompt_open, |el| {
                el.child(ui::about_modal::render_deb_update_modal(self, cx))
            })
    }
}

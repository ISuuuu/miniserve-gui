use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

mod autostart;
mod commands;
mod http;
mod portable_updater;
mod state;
mod utils;

/// 便携版更新 helper 进程入口。必须在 main() 最开头调用（Tauri 初始化之前）。
pub fn run_portable_update_helper_if_requested() -> bool {
    portable_updater::run_helper_if_requested()
}

// ============ Windows Job Object (防止子进程成为孤儿) ============

#[cfg(windows)]
pub(crate) mod job_object {
    use std::ffi::c_void;

    type HANDLE = *mut c_void;
    type BOOL = i32;

    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

    /// JOBOBJECT_BASIC_LIMIT_INFORMATION on x64
    #[repr(C)]
    struct BasicLimitInfo {
        per_process_user_time_limit: i64,   // LARGE_INTEGER
        per_job_user_time_limit: i64,       // LARGE_INTEGER
        limit_flags: u32,                   // DWORD
        _pad1: u32,                         // padding for SIZE_T alignment
        minimum_working_set_size: usize,    // SIZE_T
        maximum_working_set_size: usize,    // SIZE_T
        active_process_limit: u32,          // DWORD
        _pad2: u32,                         // padding for ULONG_PTR alignment
        affinity: usize,                    // ULONG_PTR
        priority_class: u32,                // DWORD
        scheduling_class: u32,              // DWORD
    }

    /// JOBOBJECT_EXTENDED_LIMIT_INFORMATION on x64 (144 bytes)
    #[repr(C)]
    struct ExtendedLimitInfo {
        basic: BasicLimitInfo,              // 64 bytes
        io_counters: [u8; 48],              // IO_COUNTERS
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(lp_job_attributes: *const c_void, lp_name: *const u16) -> HANDLE;
        fn SetInformationJobObject(
            h_job: HANDLE,
            job_object_info_class: i32,
            lp_job_object_info: *const c_void,
            cb_job_object_info_length: u32,
        ) -> BOOL;
        fn AssignProcessToJobObject(h_job: HANDLE, h_process: HANDLE) -> BOOL;
        fn CloseHandle(h_object: HANDLE) -> BOOL;
    }

    /// 创建一个 Job Object，设置 KILL_ON_JOB_CLOSE 标志
    /// 当最后一个句柄关闭时，所有子进程会被自动杀死
    pub fn create_kill_on_close_job() -> Result<HANDLE, String> {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(format!(
                    "CreateJobObjectW failed: {}",
                    std::io::Error::last_os_error()
                ));
            }

            let mut info: ExtendedLimitInfo = std::mem::zeroed();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            // JobObjectExtendedLimitInformation = 9
            let ret = SetInformationJobObject(
                job,
                9,
                &info as *const _ as *const c_void,
                std::mem::size_of::<ExtendedLimitInfo>() as u32,
            );
            if ret == 0 {
                let err = std::io::Error::last_os_error();
                log::error!(
                    "[JobObject] SetInformationJobObject failed: {} (size={})",
                    err,
                    std::mem::size_of::<ExtendedLimitInfo>()
                );
                let _ = CloseHandle(job);
                return Err(format!("SetInformationJobObject failed: {}", err));
            }

            log::info!(
                "[JobObject] Created OK (size={})",
                std::mem::size_of::<ExtendedLimitInfo>()
            );
            Ok(job)
        }
    }

    /// 将子进程分配到 Job Object
    pub fn assign_process_to_job(job: HANDLE, process_handle: HANDLE) -> Result<(), String> {
        unsafe {
            let ret = AssignProcessToJobObject(job, process_handle);
            if ret == 0 {
                return Err(format!(
                    "AssignProcessToJobObject failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        }
    }

    /// 关闭 Job Object 句柄（会触发 KILL_ON_JOB_CLOSE）
    pub fn close_job(job: HANDLE) {
        unsafe {
            let _ = CloseHandle(job);
        }
    }
}

// ============ App Entry ============

pub struct TrayMenuState {
    pub show_item: MenuItem<tauri::Wry>,
    pub quit_item: MenuItem<tauri::Wry>,
}

fn is_chinese_locale() -> bool {
    if let Ok(lang) = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
    {
        if !lang.is_empty() {
            return lang.to_lowercase().starts_with("zh");
        }
    }

    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language ID 0x04 = LANG_CHINESE
        return (lang_id & 0x3ff) == 0x04;
    }

    #[cfg(not(windows))]
    false
}

pub fn show_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();

        #[cfg(target_os = "windows")]
        {
            let _ = win.set_always_on_top(true);
            let _ = win.set_always_on_top(false);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 只在 debug 模式下初始化 logger，避免 release 模式弹出控制台
    #[cfg(debug_assertions)]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    
    #[cfg(debug_assertions)]
    log::info!("miniserve-gui starting...");

    // 非阻塞清理便携版更新残留的工作目录
    portable_updater::schedule_cleanup_from_environment();

    // 仅在正式版中同步开机自启路径（如便携版移动目录或 AppImage 改名），避免开发模式覆盖正式版配置
    #[cfg(not(debug_assertions))]
    if let Err(e) = autostart::sync_if_enabled() {
        log::warn!("同步开机自启路径失败: {}", e);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // 开机自启触发的第二实例不应把已存在的窗口弹出来
            if !args.iter().any(|arg| arg == autostart::AUTOSTART_ARG) {
                show_window(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(state::AppState::default())
        .setup(|app| {
            // 创建托盘菜单
            let is_zh = is_chinese_locale();
            let show_item = MenuItem::with_id(
                app,
                "show",
                if is_zh { "显示窗口" } else { "Show Window" },
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(
                app,
                "quit",
                if is_zh { "退出" } else { "Quit" },
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            app.manage(TrayMenuState {
                show_item: show_item.clone(),
                quit_item: quit_item.clone(),
            });

            // 创建系统托盘
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("miniserve-gui")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        show_window(app);
                    }
                    "quit" => {
                        let state = app.state::<state::AppState>();
                        let _ = state.kill_child();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        show_window(app);
                    }
                })
                .build(app)?;

            // 拦截窗口关闭事件，改为隐藏到托盘
            let win = app.get_webview_window("main").unwrap();
            let win_clone = win.clone();
            win.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    // 阻止默认关闭行为
                    api.prevent_close();
                    // 隐藏窗口
                    let _ = win_clone.hide();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_engine_status,
            commands::download_engine,
            commands::load_config,
            commands::save_config,
            commands::start_server,
            commands::stop_server,
            commands::get_server_status,
            commands::generate_qr,
            commands::get_install_dir,
            commands::get_autostart_status,
            commands::set_autostart,
            commands::get_startup_mode,
            commands::get_updater_config,
            commands::fetch_update_manifest,
            commands::download_and_install_update,
            commands::get_package_type,
            commands::show_window_command,
            commands::update_tray_menu,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

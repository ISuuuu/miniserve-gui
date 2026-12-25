use gpui_kit::Window;

#[cfg(windows)]
pub fn extract_hwnd(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn extract_hwnd(_window: &Window) -> Option<isize> {
    None
}

#[cfg(windows)]
pub fn hide_window(hwnd: Option<isize>) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

    if let Some(raw) = hwnd {
        unsafe {
            let _ = ShowWindow(HWND(raw as *mut c_void), SW_HIDE);
        }
    }
}

#[cfg(windows)]
pub fn show_window(hwnd: Option<isize>, window: &mut Window, _activation_token: Option<&str>) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_NOTOPMOST,
        HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SW_RESTORE, SW_SHOW,
    };

    if let Some(raw) = hwnd {
        let handle = HWND(raw as *mut c_void);
        unsafe {
            if IsIconic(handle).as_bool() {
                let _ = ShowWindow(handle, SW_RESTORE);
            } else {
                let _ = ShowWindow(handle, SW_SHOW);
            }
            // 短暂置顶再取消置顶，绕过 Windows 对非前台进程 SetForegroundWindow 的焦点限制
            let _ = SetWindowPos(
                handle,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            let _ = SetWindowPos(
                handle,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            );
            let _ = BringWindowToTop(handle);
            let _ = SetForegroundWindow(handle);
        }
    }
    window.activate_window();
}

#[cfg(target_os = "linux")]
pub fn show_window(_hwnd: Option<isize>, window: &mut Window, activation_token: Option<&str>) {
    if let Some(token) = activation_token {
        if try_activate_wayland_window(window, token) {
            return;
        }
    }
    window.activate_window();
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn show_window(_hwnd: Option<isize>, window: &mut Window, _activation_token: Option<&str>) {
    window.activate_window();
}

#[cfg(target_os = "linux")]
pub fn activate_new_window(window: &Window, activation_token: Option<&str>) {
    if let Some(token) = activation_token {
        let _ = try_activate_wayland_window(window, token);
    }
}

#[cfg(not(target_os = "linux"))]
pub fn activate_new_window(_window: &Window, _activation_token: Option<&str>) {}

#[cfg(target_os = "linux")]
fn try_activate_wayland_window(window: &Window, token: &str) -> bool {
    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_backend::sys::client::{Backend, ObjectId};
    use wayland_client::globals::{registry_queue_init, GlobalListContents};
    use wayland_client::protocol::{wl_registry, wl_surface::WlSurface};
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
    use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{
        self, XdgActivationV1,
    };

    struct ActivationState;

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ActivationState {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<XdgActivationV1, ()> for ActivationState {
        fn event(
            _: &mut Self,
            _: &XdgActivationV1,
            _: xdg_activation_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    let token = token.trim();
    if token.is_empty() {
        return false;
    }

    let (Ok(display_handle), Ok(window_handle)) = (
        HasDisplayHandle::display_handle(window),
        HasWindowHandle::window_handle(window),
    ) else {
        return false;
    };

    let (RawDisplayHandle::Wayland(dh), RawWindowHandle::Wayland(wh)) =
        (display_handle.as_raw(), window_handle.as_raw())
    else {
        return false;
    };

    // SAFETY: `dh.display` 与 `wh.surface` 均借用自当前存活的 `gpui::Window`，
    // 在本函数返回前保持有效；`from_foreign_display` 不会在 Drop 时断开宿主连接，
    // `ObjectId::from_ptr` 也不会接管或销毁宿主的 `wl_surface`。
    let backend = unsafe { Backend::from_foreign_display(dh.display.as_ptr().cast()) };
    let conn = Connection::from_backend(backend);

    let Ok(surface_id) =
        (unsafe { ObjectId::from_ptr(WlSurface::interface(), wh.surface.as_ptr().cast()) })
    else {
        return false;
    };
    let Ok(surface) = WlSurface::from_id(&conn, surface_id) else {
        return false;
    };

    let (globals, queue) = match registry_queue_init::<ActivationState>(&conn) {
        Ok(res) => res,
        Err(e) => {
            log::debug!("初始化 Wayland registry 失败，回退默认窗口激活: {e}");
            return false;
        }
    };
    let activation = match globals.bind::<XdgActivationV1, _, _>(&queue.handle(), 1..=1, ()) {
        Ok(obj) => obj,
        Err(e) => {
            log::debug!("绑定 xdg_activation_v1 失败，回退默认窗口激活: {e}");
            return false;
        }
    };

    activation.activate(token.to_string(), &surface);
    activation.destroy();
    if let Err(e) = conn.flush() {
        log::warn!("刷新 Wayland XDG 激活请求失败: {e}");
        return false;
    }
    true
}

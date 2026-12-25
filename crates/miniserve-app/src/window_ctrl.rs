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

#[cfg(not(windows))]
pub fn hide_window(_hwnd: Option<isize>) {}

#[cfg(windows)]
pub fn show_window(hwnd: Option<isize>, window: &mut Window) {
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

#[cfg(not(windows))]
pub fn show_window(_hwnd: Option<isize>, window: &mut Window) {
    window.activate_window();
}

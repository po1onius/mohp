use gpui::{DisplayId, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromWindow},
    UI::WindowsAndMessaging::*,
};

pub fn active_display() -> Option<DisplayId> {
    let monitor = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
    (!monitor.is_null()).then(|| DisplayId::new(monitor as u64))
}

pub fn prevent_activation(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::Win32(win) = handle.as_raw() {
        unsafe {
            let hwnd = win.hwnd.get() as _;
            let flags = GetWindowLongW(hwnd, GWL_EXSTYLE);
            SetWindowLongW(hwnd, GWL_EXSTYLE, flags | WS_EX_NOACTIVATE as i32);
        }
    }
}

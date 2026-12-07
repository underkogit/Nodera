#[cfg(windows)]
pub fn darken(frame: &eframe::Frame) -> bool {
    use std::ffi::c_void;

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    const IMMERSIVE_DARK_MODE: u32 = 20;
    const IMMERSIVE_DARK_MODE_LEGACY: u32 = 19;

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            window: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    let Ok(handle) = frame.window_handle() else {
        return false;
    };

    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return false;
    };

    let hwnd = window.hwnd.get() as *mut c_void;
    let on: i32 = 1;
    let value = std::ptr::addr_of!(on).cast::<c_void>();

    for attribute in [IMMERSIVE_DARK_MODE, IMMERSIVE_DARK_MODE_LEGACY] {
        if unsafe { DwmSetWindowAttribute(hwnd, attribute, value, 4) } == 0 {
            return true;
        }
    }

    false
}

#[cfg(not(windows))]
pub fn darken(_frame: &eframe::Frame) -> bool {
    true
}

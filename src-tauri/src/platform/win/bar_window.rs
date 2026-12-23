//! Native handling of the action bar window: it must never take focus.

use std::sync::atomic::{AtomicIsize, Ordering};

pub use crate::platform::plain_window::{hide_bar, show_bar};
use tauri::WebviewWindow;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, GetWindowRect, IsWindowVisible, SetWindowLongW, GWL_EXSTYLE,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

static BAR_HWND: AtomicIsize = AtomicIsize::new(0);

/// Make a window non-activating at the Windows level so it never steals focus.
pub fn apply_no_activate(window: &WebviewWindow) {
    {
        if let Ok(handle) = window.hwnd() {
            BAR_HWND.store(handle.0 as isize, Ordering::Relaxed);
            // tauri's HWND may come from a different `windows` crate version;
            // re-wrap through the raw pointer to match our own crate's type.
            let hwnd = windows::Win32::Foundation::HWND(handle.0 as *mut core::ffi::c_void);
            unsafe {
                let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let ex = ex | (WS_EX_NOACTIVATE.0 as i32) | (WS_EX_TOOLWINDOW.0 as i32);
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex);
            }
        }
    }
}

/// Whether the action bar window is currently visible. Safe from any thread.
pub fn bar_visible() -> bool {
    let raw = BAR_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return false;
    }
    unsafe {
        IsWindowVisible(windows::Win32::Foundation::HWND(raw as *mut core::ffi::c_void))
            .as_bool()
    }
}

/// Whether a screen point lies inside the action bar window. Safe from any thread.
pub fn bar_contains(x: i32, y: i32) -> bool {
    let raw = BAR_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return false;
    }
    unsafe {
        let mut rect = RECT::default();
        let hwnd = windows::Win32::Foundation::HWND(raw as *mut core::ffi::c_void);
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
        } else {
            false
        }
    }
}

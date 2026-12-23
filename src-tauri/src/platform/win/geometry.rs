//! Cursor position and monitor work area, in physical pixels.

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};

pub use crate::platform::plain_window::{to_position, window_size};

pub fn cursor_pos() -> Result<(i32, i32), String> {
    let mut pt = POINT::default();
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt)
            .map_err(|err| err.to_string())?;
    }
    Ok((pt.x, pt.y))
}

pub fn work_area(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = std::mem::zeroed::<MONITORINFO>();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let rc = info.rcWork;
        Some((rc.left, rc.top, rc.right, rc.bottom))
    }
}

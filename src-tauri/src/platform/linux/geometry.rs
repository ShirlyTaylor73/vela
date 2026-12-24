//! Cursor position and monitor work area, in physical pixels. Wayland hides
//! both from apps; callers then leave the window where it is.

use std::sync::OnceLock;

use tauri::AppHandle;

static APP: OnceLock<AppHandle> = OnceLock::new();

pub(super) fn set_app(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn cursor_pos() -> Result<(i32, i32), String> {
    if super::is_wayland() {
        return Err("Wayland 不提供光标位置。".into());
    }
    let app = APP.get().ok_or("应用尚未启动。")?;
    let position = app.cursor_position().map_err(|err| err.to_string())?;
    Ok((position.x.round() as i32, position.y.round() as i32))
}

pub fn work_area(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    let app = APP.get()?;
    let monitor = app
        .monitor_from_point(x as f64, y as f64)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let area = monitor.work_area();
    Some((
        area.position.x,
        area.position.y,
        area.position.x + area.size.width as i32,
        area.position.y + area.size.height as i32,
    ))
}

pub use crate::platform::plain_window::{to_position, window_size};

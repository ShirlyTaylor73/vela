//! Window handling for platforms where Tauri's own show/hide/focus is enough.

use tauri::WebviewWindow;

pub mod panel_window {
    use super::WebviewWindow;

    /// Show the result card and give it keyboard focus.
    pub fn show(window: &WebviewWindow) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }

    /// Bring the card back after a writeback. Only macOS hides it for that.
    pub fn reshow(_window: &WebviewWindow) {}
}

pub mod permission {
    //! Only macOS gates selection capture behind a user permission.

    pub fn granted() -> bool {
        true
    }

    pub fn request() {}
}

pub fn show_bar(window: &WebviewWindow) {
    let _ = window.show();
}

pub fn hide_bar(window: &WebviewWindow) {
    let _ = window.hide();
}

// These platforms position windows in physical pixels.

pub fn to_position(x: i32, y: i32) -> tauri::Position {
    tauri::PhysicalPosition::new(x, y).into()
}

/// Window size in the unit used by `cursor_pos` and `work_area`.
pub fn window_size(size: tauri::PhysicalSize<u32>, _scale: f64) -> (i32, i32) {
    (size.width as i32, size.height as i32)
}

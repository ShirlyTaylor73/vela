//! Linux implementation: translation, settings and clipboard only. Reading the
//! selection of other apps and writing back into them are not supported yet;
//! `selection_stubs` answers "unsupported" for those.

pub mod clipboard;
pub mod geometry;
pub mod locale;
pub mod paths;
mod selection_stubs;

pub use super::keyring_secrets as secrets;
pub use super::plain_window::{panel_window, permission};
pub use super::unsupported::{ocr, screenshot, speech};
pub use selection_stubs::{accessibility, context, copykey, input, picker, target, typing};

pub mod bar_window {
    pub use crate::platform::plain_window::{hide_bar, show_bar};

    pub fn apply_no_activate(_window: &tauri::WebviewWindow) {}
}

pub fn capabilities() -> super::Capabilities {
    super::Capabilities {
        selection: false,
        writeback: false,
        screenshot: false,
        speech: false,
        // Wayland has no global shortcuts for ordinary apps.
        global_shortcut: !is_wayland(),
    }
}

pub fn register_plugins(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

/// One-time setup on the main thread, before any window is shown.
pub fn setup(app: &tauri::AppHandle) {
    geometry::set_app(app.clone());
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty())
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
}

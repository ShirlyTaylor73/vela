//! macOS implementation: Accessibility API, a listen-only event tap, CGEvent
//! keystrokes, NSPasteboard and Keychain.
//!
//! All coordinates in this directory are global points with the origin at the
//! top left of the primary display, not physical pixels: macOS positions
//! windows in points, and mixed-scale displays only line up in points.

mod ax;
pub mod bar_window;
pub mod clipboard;
pub mod context;
pub mod copykey;
pub mod geometry;
pub mod input;
pub mod locale;
pub mod panel_window;
pub mod paths;
pub mod permission;
pub mod picker;
pub mod target;
pub mod typing;

pub mod accessibility {
    pub use super::ax::selection;
}

pub use super::keyring_secrets as secrets;
pub use super::unsupported::{ocr, screenshot, speech};

pub fn capabilities() -> super::Capabilities {
    super::Capabilities {
        selection: true,
        writeback: true,
        screenshot: false,
        speech: false,
        global_shortcut: true,
    }
}

pub fn register_plugins(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.plugin(tauri_nspanel::init())
}

/// One-time setup on the main thread, before any window is shown.
pub fn setup(app: &tauri::AppHandle) {
    // Menu-bar app: no Dock icon, and showing a window never activates Vela.
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    panel_window::convert(app);
    bar_window::convert(app);
}

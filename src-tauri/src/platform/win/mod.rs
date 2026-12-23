//! Windows implementation: UI Automation, low-level hooks, SendInput, Win32
//! clipboard, GDI, Windows.Media.Ocr, DPAPI and SAPI voices.

pub mod bar_window;
pub mod clipboard;
pub mod context;
pub mod copykey;
mod dpapi;
pub mod geometry;
pub mod input;
pub mod locale;
pub mod ocr;
pub mod paths;
pub mod picker;
pub mod screenshot;
pub mod secrets;
pub mod speech;
pub mod target;
pub mod typing;
pub mod uia;

pub use super::plain_window::{panel_window, permission};

pub mod accessibility {
    pub use super::uia::uia_selection as selection;
}

pub fn capabilities() -> super::Capabilities {
    super::Capabilities {
        selection: true,
        writeback: true,
        screenshot: true,
        speech: true,
        global_shortcut: true,
    }
}

pub fn register_plugins(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

/// One-time setup on the main thread, before any window is shown.
pub fn setup(_app: &tauri::AppHandle) {}

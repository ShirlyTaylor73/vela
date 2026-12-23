//! The entry icon as a panel that never takes the keyboard, so clicking it
//! leaves the selection in the source app alone.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::OnceLock;

use dispatch2::run_on_main;
use tauri::{Manager, WebviewWindow};
use tauri_nspanel::{tauri_panel, PanelHandle, WebviewWindowExt};

tauri_panel! {
    panel!(BarPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

static PANEL: OnceLock<PanelHandle<tauri::Wry>> = OnceLock::new();
/// Mirrors of the window state, readable from the event-tap thread, which must
/// never wait for the main thread.
static VISIBLE: AtomicBool = AtomicBool::new(false);
static WINDOW_NUMBER: AtomicI64 = AtomicI64::new(0);

pub(super) fn convert(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("bar") else {
        return;
    };
    match window.to_panel::<BarPanel>() {
        Ok(panel) => {
            super::panel_window::configure(&panel);
            let _ = PANEL.set(panel);
        }
        Err(err) => eprintln!("Vela could not turn the bar into a panel: {err}"),
    }
}

/// The panel class already prevents activation.
pub fn apply_no_activate(_window: &WebviewWindow) {}

pub fn show_bar(window: &WebviewWindow) {
    let window = window.clone();
    run_on_main(move |_| match PANEL.get() {
        Some(panel) => {
            panel.show();
            WINDOW_NUMBER.store(panel.as_panel().windowNumber() as i64, Ordering::Relaxed);
        }
        None => {
            let _ = window.show();
        }
    });
    VISIBLE.store(true, Ordering::Relaxed);
}

pub fn hide_bar(window: &WebviewWindow) {
    VISIBLE.store(false, Ordering::Relaxed);
    let _ = window.hide();
}

pub(super) fn visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

pub(super) fn is_bar(window_number: i64) -> bool {
    let own = WINDOW_NUMBER.load(Ordering::Relaxed);
    own != 0 && own == window_number
}

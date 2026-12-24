//! The result card as a non-activating panel. It can take the keyboard without
//! making Vela the active app, so the source app keeps its selection and its
//! place in front, and the card also shows over full-screen apps.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use dispatch2::run_on_main;
use objc2_app_kit::{NSWindowCollectionBehavior, NSWindowStyleMask};
use tauri::{window::Color, Manager, WebviewWindow};
use tauri_nspanel::{tauri_panel, ManagerExt, PanelHandle, WebviewWindowExt};

tauri_panel! {
    panel!(CardPanel {
        config: {
            can_become_key_window: true,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

static PANEL: OnceLock<PanelHandle<tauri::Wry>> = OnceLock::new();
/// The card was taken off screen for a writeback and should come back.
static HIDDEN_FOR_WRITE: AtomicBool = AtomicBool::new(false);

pub(super) fn convert(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("panel") else {
        return;
    };
    match window.to_panel::<CardPanel>() {
        Ok(panel) => {
            configure(&panel);
            // The page draws the rounded card, so the window behind it must not
            // paint its square corners. The system shadow then follows the card.
            panel.set_transparent(true);
            if let Err(err) = window.set_background_color(Some(Color(0, 0, 0, 0))) {
                eprintln!("Vela card keeps square corners: {err}");
            }
            let _ = PANEL.set(panel);
        }
        Err(err) => eprintln!("Vela could not turn the card into a panel: {err}"),
    }
}

/// Settings shared by the card and the bar.
pub(super) fn configure(panel: &PanelHandle<tauri::Wry>) {
    if let Err(err) = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel) {
        eprintln!("Vela panel stays activating: {err}");
    }
    // Panels hide with their app by default, and Vela is never the active app.
    panel.set_hides_on_deactivate(false);
    panel.set_collection_behavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
}

/// Show the result card and give it keyboard focus.
pub fn show(window: &WebviewWindow) {
    HIDDEN_FOR_WRITE.store(false, Ordering::SeqCst);
    let window = window.clone();
    run_on_main(move |_| match window.app_handle().get_webview_panel("panel") {
        Ok(panel) => panel.show_and_make_key(),
        Err(_) => {
            let _ = window.show();
            let _ = window.set_focus();
        }
    });
}

/// If the card has the keyboard, take it off screen so the source app gets the
/// keyboard back. Returns whether anything changed.
pub(super) fn release_keyboard() -> bool {
    run_on_main(|_| {
        let Some(panel) = PANEL.get() else {
            return false;
        };
        if !panel.as_panel().isKeyWindow() {
            return false;
        }
        panel.hide();
        HIDDEN_FOR_WRITE.store(true, Ordering::SeqCst);
        true
    })
}

/// Bring the card back after a writeback, without taking the keyboard.
pub fn reshow(_window: &WebviewWindow) {
    if !HIDDEN_FOR_WRITE.swap(false, Ordering::SeqCst) {
        return;
    }
    run_on_main(|_| {
        if let Some(panel) = PANEL.get() {
            panel.show();
        }
    });
}

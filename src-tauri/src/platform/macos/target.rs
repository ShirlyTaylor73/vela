//! Target bookkeeping: remember the source app before Vela shows a window,
//! then make sure it has the keyboard again before writing.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};

use super::{ax, context, panel_window};

static SOURCE: Mutex<Option<(i32, String)>> = Mutex::new(None);

pub fn remember() {
    let front = context::frontmost();
    if let Ok(mut slot) = SOURCE.lock() {
        *slot = front;
    }
}

fn source() -> Option<(i32, String)> {
    SOURCE.lock().ok()?.clone()
}

pub fn source_exe() -> String {
    source().map(|(_, id)| id).unwrap_or_default()
}

/// What the Accessibility API said about the source's focused element, if it
/// was read. Better than guessing from the app name.
pub fn source_editable() -> Option<bool> {
    ax::last_editable(source()?.0)
}

/// Give the keyboard back to the source app and confirm it is in front.
/// Nothing may be typed if this fails.
pub fn switch_back_and_verify() -> Result<u32, String> {
    let Some((pid, _)) = source() else {
        return Err("没有找到原来的输入框，译文可以复制。".into());
    };
    if !context::is_running(pid) {
        return Err("原来的应用已经退出，译文可以复制。".into());
    }
    // The card is a non-activating panel: the source app is usually still in
    // front, but while the card is the key window it receives the keystrokes.
    let released = panel_window::release_keyboard();

    if !is_front(pid) {
        autoreleasepool(|_| {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
                app.activateWithOptions(NSApplicationActivationOptions(0));
            }
        });
        for _ in 0..80 {
            if is_front(pid) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !is_front(pid) {
            return Err("无法切回原来的窗口，译文可以复制。".into());
        }
        thread::sleep(Duration::from_millis(120));
    } else if released {
        thread::sleep(Duration::from_millis(120));
    }
    Ok(pid as u32)
}

fn is_front(pid: i32) -> bool {
    context::frontmost().is_some_and(|(front, _)| front == pid)
}

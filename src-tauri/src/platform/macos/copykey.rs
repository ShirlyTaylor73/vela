//! Method two: simulated copy. Backs up the clipboard, sends ⌘C, waits for the
//! change count to move, reads the text and restores the backup.

use std::time::{Duration, Instant};

use super::context::Ctx;
use super::{clipboard, input, permission};
use crate::capture::error::{sanitize, CaptureError, Outcome, Via};
use crate::capture::log;

const COPY_WAIT: Duration = Duration::from_millis(850);

pub fn copykey_selection(ctx: &Ctx, allow_partial: bool) -> Outcome {
    if !permission::granted() {
        return Outcome::Failed(CaptureError::NeedsAccessibility);
    }
    if !input::wait_modifiers_released(Duration::from_millis(500)) {
        return Outcome::Failed(CaptureError::Other("请松开按键。".into()));
    }
    let snap = match clipboard::backup() {
        Ok(snap) => snap,
        Err(err) => return Outcome::Failed(CaptureError::Other(err)),
    };
    if !snap.restorable && !allow_partial {
        return Outcome::Failed(CaptureError::Other(
            "剪贴板里有无法完整备份的格式，已放弃以免弄丢内容。".into(),
        ));
    }

    let before = clipboard::sequence();
    if !input::send_chord(&[input::PRIMARY], input::KEY_C) {
        return Outcome::Failed(CaptureError::InputBlocked);
    }
    let text = wait_for_text(before);
    let after = clipboard::sequence();
    log::log_diag(&format!(
        "copykey finish method=cmd_c changed={} has_text={} exe={}",
        after != before,
        text.is_some(),
        ctx.exe
    ));
    if after != before {
        clipboard::restore(snap, after);
    }
    match text.as_deref().and_then(sanitize) {
        Some(text) => Outcome::Text { text, via: Via::CopyKey },
        None => Outcome::NoSelection,
    }
}

fn wait_for_text(before: isize) -> Option<String> {
    let start = Instant::now();
    while start.elapsed() < COPY_WAIT {
        std::thread::sleep(Duration::from_millis(10));
        if clipboard::sequence() != before {
            // The count moves when the clipboard is cleared, just before the
            // new contents arrive.
            if let Some(text) = clipboard::read_text() {
                return Some(text);
            }
        }
    }
    None
}

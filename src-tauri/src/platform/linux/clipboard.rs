//! Plain-text clipboard access.

use std::sync::Mutex;

use arboard::Clipboard;

/// The app that copied text has to serve it on Linux, so the handle must live
/// as long as Vela does.
static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);

fn with_clipboard<T>(f: impl FnOnce(&mut Clipboard) -> Option<T>) -> Option<T> {
    let mut guard = CLIPBOARD.lock().ok()?;
    if guard.is_none() {
        *guard = Clipboard::new().ok();
    }
    f(guard.as_mut()?)
}

pub fn set_text(text: &str) -> Result<(), String> {
    with_clipboard(|clipboard| clipboard.set_text(text).ok())
        .ok_or_else(|| "无法写入剪贴板，请再试一次。".into())
}

pub fn read_text() -> Option<String> {
    with_clipboard(|clipboard| clipboard.get_text().ok())
}

/// Backup and restore only serve capture and writeback, which are unsupported.
pub struct Snapshot {
    pub restorable: bool,
}

pub fn backup() -> Result<Snapshot, String> {
    Ok(Snapshot { restorable: false })
}

pub fn restore(_snap: Snapshot, _seq_after: u32) {}

pub fn sequence() -> u32 {
    0
}

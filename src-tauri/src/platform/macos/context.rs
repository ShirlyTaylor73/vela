//! Snapshot of the trigger moment: which app is in front.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};

pub struct Ctx {
    /// Bundle identifier (e.g. "com.apple.Safari"); shared code calls it `exe`.
    pub exe: String,
}

pub fn collect() -> Ctx {
    Ctx {
        exe: frontmost().map(|(_, id)| id).unwrap_or_default(),
    }
}

/// PID and bundle identifier of the app that owns the menu bar. Vela's own
/// non-activating panels never change this.
pub fn frontmost() -> Option<(i32, String)> {
    autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        Some((app.processIdentifier(), identifier(&app)))
    })
}

pub fn is_running(pid: i32) -> bool {
    autoreleasepool(|_| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .is_some_and(|app| !app.isTerminated())
    })
}

fn identifier(app: &NSRunningApplication) -> String {
    app.bundleIdentifier()
        .or_else(|| app.localizedName())
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// Foreground app for prefetch diagnostics (never titles / text).
pub fn focus_pair() -> (String, String) {
    (collect().exe, String::new())
}

/// Whether an on-screen window belongs to Vela, e.g. text selected inside the
/// result card. Needs no permission: only the owner PID is read.
pub fn owns_window(window_number: i64) -> bool {
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
    use objc2_core_graphics::{
        kCGWindowOwnerPID, CGWindowListCopyWindowInfo, CGWindowListOption,
    };

    if window_number <= 0 {
        return false;
    }
    let Some(list) = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionIncludingWindow,
        window_number as u32,
    ) else {
        return false;
    };
    // SAFETY: documented to be an array of dictionaries keyed by CFString.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    list.iter().any(|info| {
        info.get(unsafe { kCGWindowOwnerPID })
            .and_then(|pid| pid.downcast::<CFNumber>().ok())
            .and_then(|pid| pid.as_i32())
            == Some(std::process::id() as i32)
    })
}

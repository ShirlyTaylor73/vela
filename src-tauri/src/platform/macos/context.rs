//! Snapshot of the trigger moment: which app is in front.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect};
use objc2_core_graphics::{
    kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
};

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

/// Window number of the frontmost Vela panel (icon or result card) at a global
/// point. Looks the windows up by position, because the window number carried
/// by event-tap events is not reliable. Needs no permission and never waits for
/// the main thread. Ordinary Vela windows sit at layer 0 and may be covered by
/// another app, so they do not count.
pub fn own_panel_at(point: CGPoint) -> Option<i64> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)?;
    // SAFETY: documented to be an array of dictionaries keyed by CFString.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let pid = i64::from(std::process::id());
    // Front to back.
    list.iter().find_map(|info| {
        let number = |key: &CFString| info.get(key)?.downcast::<CFNumber>().ok()?.as_i64();
        // SAFETY: constants of the framework.
        let (owner, layer, id, bounds) = unsafe {
            (
                kCGWindowOwnerPID,
                kCGWindowLayer,
                kCGWindowNumber,
                kCGWindowBounds,
            )
        };
        if number(owner) != Some(pid) || number(layer)? <= 0 {
            return None;
        }
        let bounds = info.get(bounds)?.downcast::<CFDictionary>().ok()?;
        let mut rect = CGRect::default();
        // SAFETY: `rect` outlives the call.
        let valid = unsafe { CGRectMakeWithDictionaryRepresentation(Some(&bounds), &mut rect) };
        (valid && contains(rect, point)).then(|| number(id))?
    })
}

fn contains(rect: CGRect, point: CGPoint) -> bool {
    let (x, y) = (point.x - rect.origin.x, point.y - rect.origin.y);
    x >= 0.0 && y >= 0.0 && x < rect.size.width && y < rect.size.height
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::CGSize;

    #[test]
    fn contains_uses_half_open_edges() {
        let rect = CGRect::new(CGPoint::new(-10.0, 20.0), CGSize::new(52.0, 52.0));
        assert!(contains(rect, CGPoint::new(-10.0, 20.0)));
        assert!(contains(rect, CGPoint::new(41.5, 71.5)));
        assert!(!contains(rect, CGPoint::new(42.0, 30.0)));
        assert!(!contains(rect, CGPoint::new(0.0, 19.5)));
    }
}

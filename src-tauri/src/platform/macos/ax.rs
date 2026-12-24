//! Method one: read the selection through the Accessibility API, without
//! touching the clipboard.

use std::collections::HashSet;
use std::ptr::NonNull;
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use objc2::rc::autoreleasepool;
use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFBoolean, CFRange, CFRetained, CFString, CFType};

use super::{context, permission};
use crate::capture::error::{sanitize, CaptureError, Outcome, Via};
use crate::capture::log;

/// Long enough for one retry after switching on an Electron app's tree.
const BUDGET: Duration = Duration::from_millis(1200);
/// Per-call limit, so an unresponsive app cannot use up the whole budget.
const CALL_TIMEOUT_SECS: f32 = 0.4;
/// Electron builds its accessibility tree shortly after being asked to.
const TREE_BUILD: Duration = Duration::from_millis(250);

/// Apps already asked to expose their tree. The setting lasts as long as the
/// process does.
static AWAKENED: Mutex<Option<HashSet<i32>>> = Mutex::new(None);
/// Whether the element last read in a given app accepts text.
static LAST_EDITABLE: Mutex<Option<(i32, bool)>> = Mutex::new(None);

pub fn selection() -> Outcome {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(autoreleasepool(|_| run()));
    });
    rx.recv_timeout(BUDGET)
        .unwrap_or(Outcome::Failed(CaptureError::Timeout))
}

/// Whether the focused element of `pid` accepted text when it was last read.
pub fn last_editable(pid: i32) -> Option<bool> {
    let guard = LAST_EDITABLE.lock().ok()?;
    guard.filter(|(seen, _)| *seen == pid).map(|(_, editable)| editable)
}

fn run() -> Outcome {
    if !permission::granted() {
        return Outcome::Failed(CaptureError::NeedsAccessibility);
    }
    let Some((pid, _)) = context::frontmost() else {
        return Outcome::Unsupported;
    };
    if pid == std::process::id() as i32 {
        return Outcome::Unsupported;
    }
    let app = unsafe { AXUIElement::new_application(pid) };
    unsafe { app.set_messaging_timeout(CALL_TIMEOUT_SECS) };

    let first = read_app(&app, pid);
    if !matches!(first, Outcome::Unsupported) || !awaken(&app, pid) {
        return first;
    }
    std::thread::sleep(TREE_BUILD);
    log::log_diag("ax retry=manual_accessibility");
    read_app(&app, pid)
}

/// Electron only builds its accessibility tree on request. Returns whether a
/// retry is worthwhile; other apps reject the attribute.
fn awaken(app: &AXUIElement, pid: i32) -> bool {
    if let Ok(mut guard) = AWAKENED.lock() {
        if !guard.get_or_insert_with(HashSet::new).insert(pid) {
            return false;
        }
    }
    let status = unsafe {
        app.set_attribute_value(
            &CFString::from_static_str("AXManualAccessibility"),
            CFBoolean::new(true).as_ref(),
        )
    };
    status == AXError::Success
}

fn read_app(app: &AXUIElement, pid: i32) -> Outcome {
    let Some(focused) = element(app, "AXFocusedUIElement") else {
        log::log_diag("ax hit=no_focus");
        return Outcome::Unsupported;
    };
    if let Ok(mut guard) = LAST_EDITABLE.lock() {
        *guard = Some((pid, is_editable(&focused)));
    }

    // The focused element, then its ancestors: web content often reports the
    // selection on the enclosing web area.
    let mut current = Some(focused);
    let mut saw_empty = false;
    for depth in 0..8 {
        let Some(node) = current else { break };
        match read_element(&node) {
            Outcome::Unsupported => {}
            Outcome::NoSelection => saw_empty = true,
            found => {
                log::log_diag(if depth == 0 { "ax hit=focus" } else { "ax hit=parent" });
                return found;
            }
        }
        current = element(&node, "AXParent");
    }
    log::log_diag("ax hit=none");
    if saw_empty {
        Outcome::NoSelection
    } else {
        Outcome::Unsupported
    }
}

fn read_element(node: &AXUIElement) -> Outcome {
    if string(node, "AXSubrole").as_deref() == Some("AXSecureTextField") {
        return Outcome::Failed(CaptureError::PasswordField);
    }
    let direct = string(node, "AXSelectedText");
    let supported = direct.is_some();
    let text = direct
        .as_deref()
        .and_then(sanitize)
        .or_else(|| by_range(node).as_deref().and_then(sanitize))
        .or_else(|| by_marker_range(node).as_deref().and_then(sanitize));
    match text {
        Some(text) => Outcome::Text { text, via: Via::Uia },
        None if supported => Outcome::NoSelection,
        None => Outcome::Unsupported,
    }
}

/// Native text views: selected character range, then the text in that range.
fn by_range(node: &AXUIElement) -> Option<String> {
    let value = attribute(node, "AXSelectedTextRange")?;
    let range = value.downcast_ref::<AXValue>()?;
    let mut selected = CFRange::new(0, 0);
    let read = unsafe {
        range.value(AXValueType::CFRange, NonNull::from(&mut selected).cast())
    };
    if !read || selected.length <= 0 {
        return None;
    }
    parameterized(node, "AXStringForRange", &value)
}

/// WebKit describes selections with opaque text markers instead of offsets.
fn by_marker_range(node: &AXUIElement) -> Option<String> {
    let range = attribute(node, "AXSelectedTextMarkerRange")?;
    parameterized(node, "AXStringForTextMarkerRange", &range)
}

fn is_editable(node: &AXUIElement) -> bool {
    matches!(
        string(node, "AXRole").as_deref(),
        Some("AXTextField" | "AXTextArea" | "AXComboBox")
    ) && settable(node, "AXValue")
}

fn settable(node: &AXUIElement, name: &'static str) -> bool {
    let mut out: u8 = 0;
    let status = unsafe {
        node.is_attribute_settable(&CFString::from_static_str(name), NonNull::from(&mut out))
    };
    status == AXError::Success && out != 0
}

fn attribute(node: &AXUIElement, name: &'static str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    let status = unsafe {
        node.copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut out))
    };
    take(status, out)
}

fn parameterized(node: &AXUIElement, name: &'static str, parameter: &CFType) -> Option<String> {
    let mut out: *const CFType = std::ptr::null();
    let status = unsafe {
        node.copy_parameterized_attribute_value(
            &CFString::from_static_str(name),
            parameter,
            NonNull::from(&mut out),
        )
    };
    let value = take(status, out)?;
    value.downcast_ref::<CFString>().map(|text| text.to_string())
}

/// "Copy" functions hand over ownership of a non-null result on success.
fn take(status: AXError, out: *const CFType) -> Option<CFRetained<CFType>> {
    if status != AXError::Success {
        return None;
    }
    NonNull::new(out.cast_mut()).map(|ptr| unsafe { CFRetained::from_raw(ptr) })
}

fn element(node: &AXUIElement, name: &'static str) -> Option<CFRetained<AXUIElement>> {
    attribute(node, name)?.downcast::<AXUIElement>().ok()
}

fn string(node: &AXUIElement, name: &'static str) -> Option<String> {
    attribute(node, name)?
        .downcast_ref::<CFString>()
        .map(|text| text.to_string())
}

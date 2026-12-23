//! Detects selection gestures with a listen-only event tap and shows the entry
//! icon. The tap thread only classifies events; anything slow (reading the
//! front app, the Accessibility API) happens on a second thread.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use objc2_core_foundation::{
    kCFRunLoopCommonModes, kCFRunLoopDefaultMode, CFMachPort, CFRetained, CFRunLoop,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType,
};
use tauri::{Emitter, Manager};

use super::{bar_window, context, input, permission, target};
use crate::capture::{self, CaptureError, Outcome, PrefetchEvent, PrefetchPhase};

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
static WORKER: OnceLock<Sender<Message>> = OnceLock::new();

/// Movement below this many points counts as a click.
const DRAG_THRESHOLD: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Drag,
    Double,
    Triple,
    ShiftClick,
    ShiftArrow,
    SelectAll,
}

impl Gesture {
    fn name(self) -> &'static str {
        match self {
            Gesture::Drag => "drag",
            Gesture::Double => "double",
            Gesture::Triple => "triple",
            Gesture::ShiftClick => "shift_click",
            Gesture::ShiftArrow => "shift_arrow",
            Gesture::SelectAll => "select_all",
        }
    }
}

/// What a left-button release means, given how far the pointer travelled.
fn mouse_gesture(distance: f64, clicks: i64, shift: bool) -> Option<Gesture> {
    if clicks >= 3 {
        Some(Gesture::Triple)
    } else if clicks == 2 {
        Some(Gesture::Double)
    } else if distance > DRAG_THRESHOLD {
        Some(Gesture::Drag)
    } else if shift {
        Some(Gesture::ShiftClick)
    } else {
        None
    }
}

/// Selection keys: Shift with arrows, Home, End or Page keys, and ⌘A.
fn key_gesture(key: u16, shift: bool, command: bool) -> Option<Gesture> {
    const NAVIGATION: [u16; 8] = [0x7B, 0x7C, 0x7D, 0x7E, 0x73, 0x77, 0x74, 0x79];
    if command && key == input::KEY_A {
        Some(Gesture::SelectAll)
    } else if shift && NAVIGATION.contains(&key) {
        Some(Gesture::ShiftArrow)
    } else {
        None
    }
}

struct Probe {
    x: i32,
    y: i32,
    gesture: Gesture,
    drag_px: i32,
    /// Window under the pointer, 0 for keyboard selections.
    window: i64,
    at: Instant,
    wall_ms: u64,
}

enum Message {
    Probe(Probe),
    Cancel,
}

pub fn start(app: tauri::AppHandle) {
    if APP.set(app).is_err() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let _ = WORKER.set(tx);
    let _ = std::thread::Builder::new()
        .name("vela-picker-probe".into())
        .spawn(move || run_worker(rx));
    let _ = std::thread::Builder::new()
        .name("vela-picker".into())
        .spawn(run_tap);
}

/// Drop a pending gesture, e.g. because a hotkey capture takes over.
pub fn hide() {
    send(Message::Cancel);
}

fn send(message: Message) {
    if let Some(tx) = WORKER.get() {
        let _ = tx.send(message);
    }
}

// --- Event tap thread -------------------------------------------------------

static DOWN: Mutex<Option<(f64, f64)>> = Mutex::new(None);

/// Waits for the permission, then listens until it is taken away again.
fn run_tap() {
    let mut told_missing = false;
    loop {
        if !permission::granted() {
            told_missing = true;
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        if told_missing {
            told_missing = false;
            if let Some(app) = APP.get() {
                let _ = app.emit("accessibility-changed", true);
            }
        }
        let Some(tap) = create_tap() else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        let Some(source) = CFMachPort::new_run_loop_source(None, Some(&tap), 0) else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        let Some(run_loop) = CFRunLoop::current() else {
            return;
        };
        let mode = unsafe { kCFRunLoopCommonModes };
        run_loop.add_source(Some(&source), mode);
        CGEvent::tap_enable(&tap, true);
        while permission::granted() {
            CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, 2.0, false);
            // The system switches a tap off if a callback was ever too slow.
            if !CGEvent::tap_is_enabled(&tap) {
                CGEvent::tap_enable(&tap, true);
            }
        }
        run_loop.remove_source(Some(&source), mode);
        tap.invalidate();
        if let Some(app) = APP.get() {
            let _ = app.emit("accessibility-changed", false);
        }
    }
}

fn create_tap() -> Option<CFRetained<CFMachPort>> {
    let mask = [
        CGEventType::LeftMouseDown,
        CGEventType::LeftMouseUp,
        CGEventType::RightMouseDown,
        CGEventType::ScrollWheel,
        CGEventType::KeyUp,
    ]
    .iter()
    .fold(0u64, |mask, kind| mask | (1 << kind.0));
    unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            std::ptr::null_mut(),
        )
    }
}

unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    _info: *mut c_void,
) -> *mut CGEvent {
    // The event is null for the two "tap disabled" notifications.
    if kind != CGEventType::TapDisabledByTimeout && kind != CGEventType::TapDisabledByUserInput {
        handle(kind, unsafe { event.as_ref() });
    }
    event.as_ptr()
}

fn handle(kind: CGEventType, event: &CGEvent) {
    let event = Some(event);
    if CGEvent::integer_value_field(event, CGEventField::EventSourceUserData) == input::VELA_TAG {
        return;
    }
    let flags = CGEvent::flags(event);
    let shift = flags.contains(CGEventFlags::MaskShift);
    let point = CGEvent::location(event);
    let window =
        CGEvent::integer_value_field(event, CGEventField::MouseEventWindowUnderMousePointer);
    match kind {
        CGEventType::LeftMouseDown => {
            if let Ok(mut down) = DOWN.lock() {
                *down = Some((point.x, point.y));
            }
            if !bar_window::is_bar(window) {
                dismiss_bar();
            }
        }
        CGEventType::LeftMouseUp => {
            let start = DOWN.lock().ok().and_then(|mut down| down.take());
            let Some((x, y)) = start else { return };
            if bar_window::is_bar(window) {
                return;
            }
            let distance = (point.x - x).hypot(point.y - y);
            let clicks = CGEvent::integer_value_field(event, CGEventField::MouseEventClickState);
            if let Some(gesture) = mouse_gesture(distance, clicks, shift) {
                request_probe(point.x, point.y, gesture, distance, window);
            }
        }
        CGEventType::RightMouseDown | CGEventType::ScrollWheel => dismiss_bar(),
        CGEventType::KeyUp => {
            dismiss_bar();
            let key = CGEvent::integer_value_field(event, CGEventField::KeyboardEventKeycode);
            let command = flags.contains(CGEventFlags::MaskCommand);
            match key_gesture(key as u16, shift, command) {
                Some(gesture) => request_probe(point.x, point.y, gesture, 0.0, 0),
                None => send(Message::Cancel),
            }
        }
        _ => {}
    }
}

fn dismiss_bar() {
    if bar_window::visible() {
        if let Some(app) = APP.get() {
            crate::windows::hide_bar(app);
        }
    }
}

fn request_probe(x: f64, y: f64, gesture: Gesture, distance: f64, window: i64) {
    send(Message::Probe(Probe {
        x: x.round() as i32,
        y: y.round() as i32,
        gesture,
        drag_px: distance as i32,
        window,
        at: Instant::now(),
        wall_ms: capture::prefetch_debug::now_ms(),
    }));
}

// --- Probe thread -----------------------------------------------------------

fn run_worker(rx: mpsc::Receiver<Message>) {
    // Only the latest gesture counts; each new one restarts the wait.
    let mut pending: Option<(Probe, Instant)> = None;
    loop {
        let message = match &pending {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some((_, due)) => rx.recv_timeout(due.saturating_duration_since(Instant::now())),
        };
        match message {
            Ok(Message::Probe(probe)) => {
                pending = objc2::rc::autoreleasepool(|_| settle(&probe))
                    .map(|wait| (due(&probe, wait), probe))
                    .map(|(due, probe)| (probe, due));
            }
            Ok(Message::Cancel) => pending = None,
            Err(RecvTimeoutError::Timeout) => {
                if let Some((probe, _)) = pending.take() {
                    objc2::rc::autoreleasepool(|_| show(&probe));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn due(probe: &Probe, wait: Duration) -> Instant {
    probe.at + wait
}

/// How long to wait before showing the icon, or `None` to ignore the gesture.
fn settle(probe: &Probe) -> Option<Duration> {
    let (pid, app_id) = context::frontmost()?;
    if pid == std::process::id() as i32
        || context::owns_window(probe.window)
        || !capture::auto_show_on_selection(&app_id)
    {
        return None;
    }
    let mut wait = u64::from(capture::selection_settle_ms(&app_id));
    let config = capture::prefetch_config();
    if config.enabled && capture::is_electron_editor(&app_id) {
        target::remember();
        match config.phase {
            PrefetchPhase::OnMouseUp => {
                capture::start_prefetch_async(prefetch_event(probe, &app_id));
            }
            PrefetchPhase::BeforeBar => wait = wait.max(config.delay_ms),
            PrefetchPhase::AfterBar => {}
        }
    }
    Some(Duration::from_millis(wait))
}

fn show(probe: &Probe) {
    let Some(app) = APP.get() else { return };
    let Some((pid, app_id)) = context::frontmost() else {
        return;
    };
    if pid == std::process::id() as i32 || !capture::auto_show_on_selection(&app_id) {
        return;
    }
    target::remember();

    let config = capture::prefetch_config();
    if config.enabled && capture::is_electron_editor(&app_id) {
        let event = prefetch_event(probe, &app_id);
        let mut suggested = "translate".to_string();
        if config.phase == PrefetchPhase::BeforeBar {
            if let Some(text) = capture::run_prefetch_before_bar(&event) {
                suggested = recommend(app, &text);
            }
        }
        crate::windows::show_bar(app, probe.x, probe.y, suggested);
        if config.phase == PrefetchPhase::AfterBar {
            capture::start_prefetch_async(event);
        }
        return;
    }

    // Reading first costs a few milliseconds and avoids an icon where nothing
    // is selected, such as after dragging a window. Never touches the clipboard.
    let suggested = match capture::probe_uia_only() {
        Outcome::Text { text, .. } => {
            capture::selection_cache::store(text.clone(), app_id);
            recommend(app, &text)
        }
        Outcome::Failed(CaptureError::PasswordField | CaptureError::NeedsAccessibility) => return,
        // The app answered and says nothing is selected.
        Outcome::NoSelection => return,
        // No usable answer: offer the icon, clicking it tries a copy.
        _ if capture::is_file_manager(&app_id) => return,
        _ => "translate".into(),
    };
    crate::windows::show_bar(app, probe.x, probe.y, suggested);
}

fn prefetch_event(probe: &Probe, app_id: &str) -> PrefetchEvent {
    let config = capture::prefetch_config();
    PrefetchEvent {
        mouseup_ms: probe.wall_ms,
        gesture: probe.gesture.name().into(),
        drag_px: probe.drag_px,
        exe: app_id.into(),
        phase: config.phase,
        delay_ms: config.delay_ms,
        budget_ms: config.budget_ms,
    }
}

fn recommend(app: &tauri::AppHandle, text: &str) -> String {
    let native = app
        .path()
        .app_config_dir()
        .map(|dir| crate::settings::load(&dir).native)
        .unwrap_or_else(|_| "zh".into());
    crate::suggest::recommend_id(
        text,
        capture::source_is_editable(),
        crate::suggest::native_lang(&native),
    )
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_release_is_classified_like_on_windows() {
        assert_eq!(mouse_gesture(0.0, 1, false), None);
        assert_eq!(mouse_gesture(12.0, 1, false), None);
        assert_eq!(mouse_gesture(12.5, 1, false), Some(Gesture::Drag));
        assert_eq!(mouse_gesture(0.0, 2, false), Some(Gesture::Double));
        assert_eq!(mouse_gesture(40.0, 2, false), Some(Gesture::Double));
        assert_eq!(mouse_gesture(0.0, 3, false), Some(Gesture::Triple));
        assert_eq!(mouse_gesture(0.0, 4, false), Some(Gesture::Triple));
        assert_eq!(mouse_gesture(0.0, 1, true), Some(Gesture::ShiftClick));
    }

    #[test]
    fn only_selection_keys_trigger_a_probe() {
        assert_eq!(key_gesture(0x7B, true, false), Some(Gesture::ShiftArrow));
        assert_eq!(key_gesture(0x7B, false, false), None);
        assert_eq!(key_gesture(input::KEY_A, false, true), Some(Gesture::SelectAll));
        assert_eq!(key_gesture(input::KEY_A, false, false), None);
        assert_eq!(key_gesture(input::KEY_C, false, true), None);
    }
}

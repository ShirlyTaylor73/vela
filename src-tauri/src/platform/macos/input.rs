//! Synthetic keystrokes. Every event carries VELA_TAG so Vela's own event tap
//! ignores it.

use std::time::{Duration, Instant};

use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
};

/// Virtual key code. Codes name physical positions on an ANSI keyboard.
pub type Key = u16;
pub const PRIMARY: Key = 0x37; // Command
pub const SHIFT: Key = 0x38;
pub const KEY_A: Key = 0x00;
pub const KEY_C: Key = 0x08;
pub const KEY_V: Key = 0x09;
pub const KEY_Z: Key = 0x06;
pub const KEY_RETURN: Key = 0x24;

/// Tag written into the user-data field of every synthetic event.
pub const VELA_TAG: i64 = 0x5645_4C41;

const MODIFIERS: CGEventFlags = CGEventFlags(
    CGEventFlags::MaskCommand.0
        | CGEventFlags::MaskControl.0
        | CGEventFlags::MaskAlternate.0
        | CGEventFlags::MaskShift.0,
);

/// The hotkey that triggers a capture is still held down at first; sending ⌘C
/// on top of it would arrive as a different shortcut.
pub fn wait_modifiers_released(max: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < max {
        let flags = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
        if !flags.intersects(MODIFIERS) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// Send a chord: key down and up with the modifiers set as event flags.
pub fn send_chord(mods: &[Key], key: Key) -> bool {
    let mut flags = CGEventFlags(0);
    for &m in mods {
        flags |= match m {
            PRIMARY => CGEventFlags::MaskCommand,
            SHIFT => CGEventFlags::MaskShift,
            _ => return false,
        };
    }
    let (Some(down), Some(up)) = (key_event(key, true), key_event(key, false)) else {
        return false;
    };
    for event in [&down, &up] {
        CGEvent::set_flags(Some(event), flags);
        post(event);
    }
    true
}

pub(super) fn key_event(key: Key, down: bool) -> Option<CFRetained<CGEvent>> {
    // A private source keeps modifiers the user is holding out of the event.
    let source = CGEventSource::new(CGEventSourceStateID::Private)?;
    let event = CGEvent::new_keyboard_event(Some(&source), key, down)?;
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, VELA_TAG);
    Some(event)
}

pub(super) fn post(event: &CGEvent) {
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(event));
}

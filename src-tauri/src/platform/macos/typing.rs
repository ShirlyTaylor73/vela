//! Unicode key events used by the character-by-character writeback fallback.

use objc2_core_graphics::CGEvent;

use super::input::{key_event, post, send_chord, KEY_RETURN, SHIFT};

pub fn send_char(ch: char) {
    if ch == '\n' {
        send_chord(&[], KEY_RETURN);
        return;
    }
    let mut buf = [0u16; 2];
    let units = ch.encode_utf16(&mut buf);
    for down in [true, false] {
        if let Some(event) = key_event(0, down) {
            unsafe {
                CGEvent::keyboard_set_unicode_string(
                    Some(&event),
                    units.len() as _,
                    units.as_ptr(),
                );
            }
            post(&event);
        }
    }
}

pub fn send_shift_enter() {
    send_chord(&[SHIFT], KEY_RETURN);
}

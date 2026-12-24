//! Write method two: type the text character-by-character with Unicode key
//! events. Fallback for targets that block paste (remote desktop, admin apps).

use std::thread;
use std::time::Duration;

use super::policy::{Newline, Policy};
use crate::platform::typing::{send_char, send_shift_enter};

const MAX_TYPED: usize = 500;

pub fn type_text(text: &str, pol: &Policy) -> Result<(), String> {
    if text.chars().count() > MAX_TYPED {
        return Err("文字较长，已放入剪贴板，请手动粘贴。".into());
    }
    let mut batch = 0usize;
    for ch in text.chars() {
        match ch {
            '\n' => {
                match pol.newline {
                    Newline::ShiftEnter => send_shift_enter(),
                    Newline::JoinWithSpace => send_char(' '),
                    Newline::AsIs => send_char('\n'),
                }
            }
            _ => send_char(ch),
        }
        batch += 1;
        if batch % 20 == 0 {
            thread::sleep(Duration::from_millis(4));
        }
    }
    Ok(())
}

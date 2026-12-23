//! Everything that needs access to other apps' windows. None of it is
//! implemented on Linux yet; `capabilities()` keeps the UI from offering it.

pub mod accessibility {
    use crate::capture::Outcome;

    pub fn selection() -> Outcome {
        Outcome::Unsupported
    }
}

pub mod context {
    pub struct Ctx {
        pub exe: String,
    }

    pub fn collect() -> Ctx {
        Ctx { exe: String::new() }
    }

    pub fn focus_pair() -> (String, String) {
        (String::new(), String::new())
    }
}

pub mod copykey {
    use super::context::Ctx;
    use crate::capture::Outcome;

    pub fn copykey_selection(_ctx: &Ctx, _allow_partial: bool) -> Outcome {
        Outcome::Unsupported
    }
}

pub mod input {
    pub type Key = u16;
    pub const PRIMARY: Key = 0;
    pub const KEY_A: Key = 1;
    pub const KEY_V: Key = 2;
    pub const KEY_Z: Key = 3;

    pub fn send_chord(_mods: &[Key], _key: Key) -> bool {
        false
    }
}

pub mod typing {
    pub fn send_char(_ch: char) {}

    pub fn send_shift_enter() {}
}

pub mod picker {
    pub fn start(_app: tauri::AppHandle) {}

    pub fn hide() {}
}

pub mod target {
    pub fn remember() {}

    pub fn source_exe() -> String {
        String::new()
    }

    pub fn source_editable() -> Option<bool> {
        Some(false)
    }

    pub fn switch_back_and_verify() -> Result<u32, String> {
        Err("当前系统暂不支持写回原来的应用，译文可以复制。".into())
    }
}

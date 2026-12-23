//! Per-application writeback rules, keyed by process name (Windows) or
//! bundle identifier (macOS). The built-in table is a starting point; users
//! can override it later through settings.

use crate::platform::input::{Key, KEY_V, PRIMARY};

pub enum Newline {
    AsIs,
    ShiftEnter,
    JoinWithSpace,
}

pub enum WriteMode {
    Paste,
    Type,
}

pub struct Policy {
    pub paste_chord: Vec<Key>,
    pub paste_key: Key,
    pub restore_ms: u64,
    pub select_all: bool,
    pub newline: Newline,
    pub mode: WriteMode,
    pub style: &'static str,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            paste_chord: vec![PRIMARY],
            paste_key: KEY_V,
            restore_ms: 300,
            select_all: false,
            newline: Newline::AsIs,
            mode: WriteMode::Paste,
            style: "natural",
        }
    }
}

pub fn for_exe(exe: &str) -> Policy {
    let exe = exe.to_ascii_lowercase();
    let mut p = Policy::default();
    match exe.as_str() {
        "wechat.exe" | "weixin.exe" | "qq.exe" | "dingtalk.exe" | "com.tencent.xinwechat"
        | "com.tencent.qq" | "com.alibaba.dingtalkmac" => {
            p.select_all = true;
            p.newline = Newline::JoinWithSpace;
            p.style = "colloquial";
        }
        "slack.exe" | "com.tinyspeck.slackmacgap" => {
            p.select_all = true;
            p.newline = Newline::ShiftEnter;
            p.style = "colloquial";
        }
        "outlook.exe" | "winword.exe" | "wps.exe" | "com.microsoft.outlook"
        | "com.microsoft.word" | "com.kingsoft.wpsoffice.mac" => {
            p.select_all = false;
            p.style = "formal";
        }
        "code.exe" | "cursor.exe" | "windsurf.exe" | "trae.exe" => {
            p.select_all = false;
        }
        "windowsterminal.exe" | "cmd.exe" | "powershell.exe" | "pwsh.exe" => {
            p.paste_chord = vec![PRIMARY];
            p.paste_key = KEY_V;
            p.select_all = false;
        }
        "mstsc.exe" | "com.microsoft.rdc.macos" => {
            p.restore_ms = 1200;
            p.mode = WriteMode::Type;
        }
        _ => {}
    }
    p
}

//! System interface language, reduced to the languages Vela supports.

pub fn ui_language() -> &'static str {
    let langid = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    match langid & 0x3FF {
        0x09 => "en",
        0x11 => "ja",
        _ => "zh",
    }
}

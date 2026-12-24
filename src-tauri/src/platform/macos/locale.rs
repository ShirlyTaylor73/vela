//! System interface language, reduced to the languages Vela supports.

use objc2_foundation::NSLocale;

pub fn ui_language() -> &'static str {
    let first = NSLocale::preferredLanguages()
        .iter()
        .next()
        .map(|tag| tag.to_string())
        .unwrap_or_default();
    match first.split(['-', '_']).next().unwrap_or("") {
        "en" => "en",
        "ja" => "ja",
        _ => "zh",
    }
}

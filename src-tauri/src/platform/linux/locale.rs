//! System interface language, reduced to the languages Vela supports.

pub fn ui_language() -> &'static str {
    let tag = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_default();
    match tag.split(['_', '.', '-']).next().unwrap_or("") {
        "en" => "en",
        "ja" => "ja",
        _ => "zh",
    }
}

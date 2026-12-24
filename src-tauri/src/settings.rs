//! Local engine choice. API keys live in the platform's encrypted store (see
//! `platform::secrets`), never in this JSON file.
//! Translation text is never stored.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::{Kind, Profile, FREE};
use crate::platform::secrets;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_mt")]
    pub mt_source: String,
    #[serde(default = "default_ai")]
    pub ai_source: String,
    /// The user's AI services. `save` never changes them; use `save_profile`
    /// and `delete_profile`.
    #[serde(default)]
    pub ai_profiles: Vec<Profile>,
    #[serde(default, skip_serializing)]
    pub deepl_key: String,
    #[serde(default)]
    pub has_deepl_key: bool,
    #[serde(default = "default_source_height")]
    pub source_height: u32,
    #[serde(default = "default_direction")]
    pub direction: String,
    #[serde(default = "default_style")]
    pub style: String,
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    #[serde(default)]
    pub allow_partial_clipboard: bool,
    #[serde(default)]
    pub local_only: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_native")]
    pub native: String,
    #[serde(default = "default_clipboard_shortcut")]
    pub clipboard_shortcut: String,
    #[serde(default = "default_screenshot_shortcut")]
    pub screenshot_shortcut: String,
    /// Show the floating icon after a selection. Off means hotkeys only.
    #[serde(default = "default_auto_show_icon")]
    pub auto_show_icon: bool,
}

fn default_auto_show_icon() -> bool {
    true
}

fn default_mt() -> String {
    "google".into()
}

fn default_ai() -> String {
    FREE.into()
}

fn default_source_height() -> u32 {
    72
}

fn default_direction() -> String {
    "auto".into()
}

fn default_style() -> String {
    "none".into()
}

fn default_display_mode() -> String {
    "compare".into()
}

fn default_theme() -> String {
    "system".into()
}

fn default_clipboard_shortcut() -> String {
    "ctrl+alt+shift+t".into()
}

fn default_screenshot_shortcut() -> String {
    "ctrl+alt+s".into()
}

/// 母语默认值：取系统界面语言，取不到（非 zh/en/ja）就回退中文。
fn default_native() -> String {
    crate::platform::locale::ui_language().into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mt_source: default_mt(),
            ai_source: default_ai(),
            ai_profiles: Vec::new(),
            deepl_key: String::new(),
            has_deepl_key: false,
            source_height: default_source_height(),
            direction: default_direction(),
            style: default_style(),
            display_mode: default_display_mode(),
            allow_partial_clipboard: false,
            local_only: false,
            theme: default_theme(),
            native: default_native(),
            clipboard_shortcut: default_clipboard_shortcut(),
            screenshot_shortcut: default_screenshot_shortcut(),
            auto_show_icon: default_auto_show_icon(),
        }
    }
}

impl Settings {
    pub fn normalize(mut self) -> Self {
        self.mt_source = match self.mt_source.as_str() {
            "google" | "microsoft" | "deepl" | "offline" => self.mt_source,
            _ => default_mt(),
        };
        self.ai_profiles.retain(|profile| valid_id(&profile.id));
        if !self.ai_profiles.iter().any(|profile| profile.id == self.ai_source) {
            self.ai_source = default_ai();
        }
        self.direction = match self.direction.as_str() {
            "auto" | "zh-en" | "en-zh" => self.direction,
            _ => default_direction(),
        };
        self.style = match self.style.as_str() {
            "none" | "academic" | "colloquial" | "formal" | "idiomatic" | "literal" => self.style,
            _ => default_style(),
        };
        self.display_mode = match self.display_mode.as_str() {
            "auto" | "ai-first" | "mt-first" | "compare" => self.display_mode,
            _ => default_display_mode(),
        };
        if self.local_only {
            self.mt_source = "offline".into();
            self.use_local_ai();
        }
        self.deepl_key = self.deepl_key.trim().to_string();
        self.theme = match self.theme.as_str() {
            "system" | "light" | "dark" | "green" | "sepia" => self.theme,
            _ => default_theme(),
        };
        self.native = match self.native.as_str() {
            "zh" | "en" | "ja" => self.native,
            _ => default_native(),
        };
        self.clipboard_shortcut = self.clipboard_shortcut.trim().to_ascii_lowercase();
        if self.clipboard_shortcut.is_empty() {
            self.clipboard_shortcut = default_clipboard_shortcut();
        }
        self.screenshot_shortcut = self.screenshot_shortcut.trim().to_ascii_lowercase();
        if self.screenshot_shortcut.is_empty() {
            self.screenshot_shortcut = default_screenshot_shortcut();
        }
        self.source_height = self.source_height.clamp(48, 400);
        self
    }

    /// The AI service in use.
    pub fn ai(&self) -> Profile {
        self.profile(&self.ai_source).unwrap_or_else(Profile::free)
    }

    pub fn profile(&self, id: &str) -> Option<Profile> {
        if id == FREE {
            return Some(Profile::free());
        }
        self.ai_profiles.iter().find(|profile| profile.id == id).cloned()
    }

    /// Select an Ollama on this computer: the one in use, else the first one,
    /// else a new one with default settings.
    fn use_local_ai(&mut self) {
        if self.ai().is_local() {
            return;
        }
        if !self.ai_profiles.iter().any(Profile::is_local) {
            let id = if self.profile(OLLAMA).is_none() { OLLAMA.into() } else { new_id() };
            self.ai_profiles.push(Profile::local_ollama(&id, ""));
        }
        if let Some(local) = self.ai_profiles.iter().find(|profile| profile.is_local()) {
            self.ai_source = local.id.clone();
        }
    }
}

const OLLAMA: &str = "ollama";

/// AI services that older versions had built in: id, name, interface, address
/// and model. Their keys are stored under the same id.
const LEGACY: [(&str, &str, Kind, &str, &str); 4] = [
    ("deepseek", "DeepSeek", Kind::Openai, "https://api.deepseek.com/v1", "deepseek-flash"),
    ("openai", "OpenAI", Kind::Openai, "https://api.openai.com/v1", "gpt-4o-mini"),
    ("moonshot", "Moonshot", Kind::Openai, "https://api.moonshot.cn/v1", "moonshot-v1-8k"),
    (
        "gemini",
        "Gemini",
        Kind::Gemini,
        "https://generativelanguage.googleapis.com/v1beta",
        "gemini-2.0-flash",
    ),
];

/// Ids name key files on Windows, and `deepl` is the key of a translation engine.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && ![FREE, "deepl"].contains(&id)
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    format!("ai-{nanos:x}")
}

/// Turn the built-in services of older versions into profiles. Returns whether
/// there were any.
fn migrate(dir: &Path, raw: &Value, settings: &mut Settings) -> bool {
    if raw.get("aiProfiles").is_some() {
        return false;
    }
    for (id, name, kind, url, model) in LEGACY {
        // Very old versions kept keys in this file.
        let mut key = raw[format!("{id}Key")].as_str().unwrap_or("").trim().to_string();
        overlay_secret(dir, &mut key, id);
        if !key.is_empty() || settings.ai_source == id {
            settings.ai_profiles.push(Profile::new(id, name, kind, url, model));
        }
    }
    let model = raw["ollamaModel"].as_str().unwrap_or("").trim();
    if !model.is_empty() || settings.ai_source == OLLAMA {
        settings.ai_profiles.push(Profile::local_ollama(OLLAMA, model));
    }
    !settings.ai_profiles.is_empty()
}

pub fn load(dir: &Path) -> Settings {
    let path = dir.join("settings.json");
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let mut parsed = serde_json::from_str::<Settings>(&raw).unwrap_or_default();
    let json = serde_json::from_str::<Value>(&raw).unwrap_or_default();
    let migrated = migrate(dir, &json, &mut parsed);
    let (mt_source, ai_source) = (parsed.mt_source.clone(), parsed.ai_source.clone());
    let mut settings = parsed.normalize();
    let local_only_engines_changed = settings.local_only
        && (settings.mt_source != mt_source || settings.ai_source != ai_source);
    overlay_secret(dir, &mut settings.deepl_key, "deepl");
    // The "has key" flags reflect the key store, recomputed on every load.
    settings.has_deepl_key = !settings.deepl_key.is_empty();
    for profile in &mut settings.ai_profiles {
        profile.key = secrets::load(dir, &profile.id);
        profile.has_key = !profile.key.is_empty();
    }
    if migrated || has_secret(&raw) || local_only_engines_changed {
        let _ = write_file(dir, &settings);
    }
    settings
}

/// Save engine/style settings and return what is now in effect. Never touches
/// API keys or AI services, so a window with stale settings cannot wipe them.
pub fn save(dir: &Path, settings: &Settings) -> Result<Settings, String> {
    let mut settings = settings.clone();
    settings.ai_profiles = load(dir).ai_profiles;
    write_file(dir, &settings.normalize())?;
    Ok(load(dir))
}

/// Add an AI service (empty `id`) or change one, and return its id. An empty
/// `key` keeps the stored one.
pub fn save_profile(dir: &Path, profile: Profile, key: &str) -> Result<String, String> {
    let mut profile = profile.cleaned()?;
    if profile.id.is_empty() {
        profile.id = new_id();
    }
    if !valid_id(&profile.id) {
        return Err("AI 服务的编号无效。".into());
    }
    let mut settings = load(dir);
    if !key.trim().is_empty() {
        secrets::store(dir, &profile.id, key)?;
    }
    let id = profile.id.clone();
    match settings.ai_profiles.iter_mut().find(|old| old.id == id) {
        Some(old) => *old = profile,
        None => settings.ai_profiles.push(profile),
    }
    write_file(dir, &settings.normalize())?;
    Ok(id)
}

/// Remove an AI service and its key.
pub fn delete_profile(dir: &Path, id: &str) -> Result<(), String> {
    let mut settings = load(dir);
    if settings.profile(id).is_none() || !valid_id(id) {
        return Ok(());
    }
    secrets::discard(dir, id)?;
    settings.ai_profiles.retain(|profile| profile.id != id);
    write_file(dir, &settings.normalize())
}

/// Persist one API key in the platform's encrypted store. Called only when the user actually enters a key.
pub fn save_key(dir: &Path, name: &str, key: &str) -> Result<(), String> {
    secrets::store(dir, name, key)
}

/// Remove a stored API key.
pub fn delete_key(dir: &Path, name: &str) -> Result<(), String> {
    secrets::discard(dir, name)
}

fn overlay_secret(dir: &Path, file_value: &mut String, name: &str) {
    let stored = secrets::load(dir, name);
    if stored.is_empty() && !file_value.is_empty() {
        let _ = secrets::store(dir, name, file_value);
    } else if !stored.is_empty() {
        *file_value = stored;
    }
}

fn write_file(dir: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let raw = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    if has_secret(&raw) {
        return Err("设置文件仍包含 Key。".into());
    }
    fs::write(dir.join("settings.json"), raw).map_err(|err| err.to_string())
}

/// Whether the settings file holds an API key, as in very old versions.
fn has_secret(raw: &str) -> bool {
    ["deeplKey", "deepseekKey", "openaiKey", "moonshotKey", "geminiKey"]
        .iter()
        .any(|name| raw.contains(&format!("\"{name}\"")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A settings folder with this `settings.json`, removed on drop.
    struct Dir(std::path::PathBuf);

    impl Dir {
        fn new(name: &str, raw: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("vela-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("settings.json"), raw).unwrap();
            Self(dir)
        }

        fn raw(&self) -> String {
            fs::read_to_string(self.0.join("settings.json")).unwrap()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn service(name: &str, kind: Kind, url: &str) -> Profile {
        Profile::new("", name, kind, url, "some-model")
    }

    #[test]
    fn local_only_uses_offline_and_an_ollama_on_this_computer() {
        let dir = Dir::new("local-only", r#"{"mtSource":"google","localOnly":true}"#);
        let loaded = load(&dir.0);
        assert_eq!((loaded.mt_source.as_str(), loaded.ai_source.as_str()), ("offline", "ollama"));
        assert!(loaded.ai().is_local());
        let persisted: Settings = serde_json::from_str(&dir.raw()).unwrap();
        assert_eq!(persisted.ai_source, "ollama");

        // An Ollama on another computer does not count, not even when selected.
        let remote = Profile { id: "ollama".into(), ..service("", Kind::Ollama, "http://nas:11434") };
        save_profile(&dir.0, remote, "").unwrap();
        let loaded = load(&dir.0);
        assert_eq!(loaded.ai_profiles.len(), 2);
        assert!(loaded.ai().is_local());
    }

    #[test]
    fn services_of_older_versions_become_profiles() {
        let dir = Dir::new(
            "migrate",
            r#"{"mtSource":"mymemory","aiSource":"deepseek","ollamaModel":"qwen3:8b"}"#,
        );
        save_key(&dir.0, "deepseek", "deepseek-secret").unwrap();
        save_key(&dir.0, "gemini", "gemini-secret").unwrap();
        let loaded = load(&dir.0);
        let ids: Vec<_> = loaded.ai_profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["deepseek", "gemini", "ollama"]);
        assert_eq!(loaded.mt_source, "google");
        assert_eq!(loaded.ai().key, "deepseek-secret");
        assert_eq!(loaded.profile("ollama").unwrap().model, "qwen3:8b");

        // Once only: a removed service does not come back.
        delete_profile(&dir.0, "deepseek").unwrap();
        let loaded = load(&dir.0);
        assert!(loaded.profile("deepseek").is_none());
        assert_eq!(loaded.ai_source, FREE);
    }

    #[test]
    fn profiles_are_added_changed_and_kept_by_save() {
        let dir = Dir::new("profiles", "{}");
        let stale = load(&dir.0);
        let kimi = service("Kimi", Kind::Openai, "https://api.moonshot.cn");
        let id = save_profile(&dir.0, kimi.clone(), "kimi-secret").unwrap();

        // A window that does not know the new service saves something else.
        let saved = save(&dir.0, &Settings { ai_source: id.clone(), ..stale }).unwrap();
        assert_eq!(saved.ai().base_url, "https://api.moonshot.cn/v1");
        assert_eq!(saved.ai().key, "kimi-secret");

        // Changing it without a key keeps the key.
        let renamed = Profile { id: id.clone(), name: "K2".into(), ..kimi };
        save_profile(&dir.0, renamed, "").unwrap();
        let loaded = load(&dir.0);
        assert_eq!(loaded.ai_profiles.len(), 1);
        assert_eq!(loaded.ai().name, "K2");
        assert_eq!(loaded.ai().key, "kimi-secret");

        for id in ["../x", "deepl", FREE] {
            let bad = Profile { id: id.into(), ..service("", Kind::Openai, "https://a.com") };
            assert!(save_profile(&dir.0, bad, "").is_err(), "{id}");
        }
    }

    #[test]
    fn saved_file_does_not_contain_api_keys() {
        let dir = Dir::new("keys", r#"{"openaiKey":"openai-secret"}"#);
        // Keys are saved through the dedicated path, never through save().
        save_key(&dir.0, "deepl", "deepl-secret").unwrap();
        // Saving a style change must not wipe the keys.
        let settings = Settings {
            style: "academic".into(),
            ..Settings::default()
        };
        let loaded = save(&dir.0, &settings).unwrap();
        assert!(!dir.raw().contains("secret"), "{}", dir.raw());
        assert!(loaded.has_deepl_key);
        assert_eq!(loaded.deepl_key, "deepl-secret");
        assert_eq!(loaded.profile("openai").unwrap().key, "openai-secret");
        // Nor does the frontend get the keys of AI services.
        assert!(!serde_json::to_string(&loaded).unwrap().contains("secret"));
    }
}

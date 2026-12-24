//! Per-user data directory, usable before a Tauri app handle exists. Matches
//! Tauri's `app_config_dir` for this bundle identifier.

use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".config")
        })
        .join("com.vela.desktop")
}

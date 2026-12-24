//! Per-user data directory, usable before a Tauri app handle exists. Matches
//! Tauri's `app_config_dir` for this bundle identifier.

use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join("Library/Application Support")
        .join("com.vela.desktop")
}

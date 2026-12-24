//! Per-user data directory, usable before a Tauri app handle exists.

use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("com.vela.desktop")
}

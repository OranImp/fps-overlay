//! Where the settings live: `%APPDATA%\FpsOverlay\settings.json` on Windows.

use std::path::PathBuf;

use fps_core::AppSettings;

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    base.unwrap_or_else(std::env::temp_dir).join("FpsOverlay")
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

/// The saved settings, and whether there were none (the first run).
pub fn load() -> (AppSettings, bool) {
    match std::fs::read_to_string(settings_path()) {
        Ok(json) => (AppSettings::from_json(&json), false),
        Err(_) => (AppSettings::default(), true),
    }
}

/// Saves atomically: a crash mid-write leaves the previous file intact.
pub fn save(settings: &AppSettings) -> std::io::Result<()> {
    let path = settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, settings.to_json())?;
    std::fs::rename(&temp, &path)
}

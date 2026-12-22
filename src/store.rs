//! Atomic JSON persistence for settings, EQ presets, queue, and mirror configuration.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::provider::mirrors::MirrorPool;
use crate::provider::{Track, default_catalog};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub eq_preset: String,
    pub crossfade_secs: f32,
    pub gapless: bool,
    pub volume: f32,
    pub mirrors: MirrorPool,
    pub queue: Vec<Track>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            eq_preset: "Flat".into(),
            crossfade_secs: 3.0,
            gapless: true,
            volume: 1.0,
            mirrors: MirrorPool::default(),
            queue: default_catalog(),
        }
    }
}

/// Resolve the writable per-app settings path on webOS or desktop Linux.
pub fn settings_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config")))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("laya-webos").join("settings.json")
}

/// Load settings from disk, falling back to defaults if missing or invalid.
pub fn load_settings(path: &Path) -> AppSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Save settings atomically via temp file + rename.
pub fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(settings).map_err(|e| format!("serialize: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("write temp settings: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("commit settings: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_json() {
        let mut s = AppSettings::default();
        s.eq_preset = "Harman TV".into();
        s.crossfade_secs = 6.5;
        let json = serde_json::to_string(&s).unwrap();
        let back: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.eq_preset, "Harman TV");
        assert!((back.crossfade_secs - 6.5).abs() < 1e-4);
    }
}

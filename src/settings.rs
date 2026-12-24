use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub accent: String,
    pub blur: u32,
    pub speed: u32,
    pub font: String,
    pub language: String,
    pub recommendations: bool,
    pub high_quality: bool,
    pub fade: u32,
    pub volume: u32,
    pub discord: bool,
    pub discord_app_id: String,
    pub discord_show_song: bool,
    pub show_history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: "#e60012".into(),
            blur: 14,
            speed: 100,
            font: "Impact".into(),
            language: "en".into(),
            recommendations: true,
            high_quality: true,
            fade: 2,
            volume: 80,
            discord: false,
            discord_app_id: String::new(),
            discord_show_song: true,
            show_history: true,
        }
    }
}

pub fn data_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("crimson-music");
    let _ = fs::create_dir_all(&dir);
    dir
}

impl Settings {
    pub fn load() -> Self {
        fs::read_to_string(data_dir().join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(data_dir().join("settings.json"), s);
        }
    }
}

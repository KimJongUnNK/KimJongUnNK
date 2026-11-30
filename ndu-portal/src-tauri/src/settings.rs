//! Einstellungen der App (nur das Erscheinungsbild), als JSON im Konfig-Ordner der App.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Wie macOS / Windows gerade eingestellt ist.
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn theme(self) -> Option<tauri::Theme> {
        match self {
            Appearance::System => None,
            Appearance::Light => Some(tauri::Theme::Light),
            Appearance::Dark => Some(tauri::Theme::Dark),
        }
    }

    pub fn menu_id(self) -> &'static str {
        match self {
            Appearance::System => "appearance_system",
            Appearance::Light => "appearance_light",
            Appearance::Dark => "appearance_dark",
        }
    }

    pub fn from_menu_id(id: &str) -> Option<Self> {
        [Appearance::System, Appearance::Light, Appearance::Dark]
            .into_iter()
            .find(|a| a.menu_id() == id)
    }
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    #[serde(default)]
    pub appearance: Appearance,
    /// „Ohne App-Zusätze“: NDU-Seiten ganz ohne Kasten und Dunkelmodus (zum Testen).
    #[serde(default)]
    pub plain: bool,
}

/// Fehlende oder kaputte Datei → Standard (wie System).
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speichern_und_laden() {
        let dir = std::env::temp_dir().join(format!("ndu-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        assert_eq!(load(&path), Settings::default());
        save(&path, &Settings { appearance: Appearance::Dark, plain: true }).unwrap();
        assert_eq!(load(&path).appearance, Appearance::Dark);
        assert!(load(&path).plain);
        // Alte Datei ohne „plain“ → aus.
        std::fs::write(&path, r#"{"appearance":"light"}"#).unwrap();
        assert!(!load(&path).plain);
        std::fs::write(&path, "kaputt").unwrap();
        assert_eq!(load(&path).appearance, Appearance::System);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn menue_ids() {
        for a in [Appearance::System, Appearance::Light, Appearance::Dark] {
            assert_eq!(Appearance::from_menu_id(a.menu_id()), Some(a));
        }
        assert_eq!(Appearance::from_menu_id("zoom_in"), None);
        assert_eq!(Appearance::Dark.theme(), Some(tauri::Theme::Dark));
        assert_eq!(Appearance::System.theme(), None);
    }
}

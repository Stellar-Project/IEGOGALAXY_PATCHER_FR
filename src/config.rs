use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::app::Game;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeMode {
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub(crate) fn from_key(key: &str) -> Self {
        match key {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::System,
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct AppSettings {
    pub game: String,
    pub patch_version: String,
    pub download_url: String,
    pub expected_sha256: String,
    pub destination: String,
    pub destination_kind: String,
    pub timeout_seconds: u64,
    pub backup_retention_count: usize,
    pub theme_mode: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            game: "bigbang".to_owned(),
            patch_version: "1.0".to_owned(),
            download_url: Game::BigBang.default_url().to_owned(),
            expected_sha256: String::new(),
            destination: String::new(),
            destination_kind: "custom".to_owned(),
            timeout_seconds: 60,
            backup_retention_count: 3,
            theme_mode: ThemeMode::System.key().to_owned(),
        }
    }
}

pub(crate) fn load() -> AppSettings {
    settings_path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn save(settings: &AppSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Ok(contents) = serde_json::to_vec_pretty(settings)
        && let Ok(temp) = tempfile::NamedTempFile::new_in(
            path.parent()
                .expect("le chemin de configuration a un parent"),
        )
    {
        let mut temp = temp;
        if std::io::Write::write_all(&mut temp, &contents).is_ok() && temp.persist(&path).is_ok() {}
    }
}

fn settings_path() -> Option<PathBuf> {
    let project = directories::ProjectDirs::from("fr", "Stellar Project", "IEGO Galaxy Patcher")?;
    std::fs::create_dir_all(project.config_dir()).ok()?;
    Some(project.config_dir().join("settings.json"))
}

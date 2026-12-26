use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatThemeConfig {
    White,
    Black,
}

impl Default for CatThemeConfig {
    fn default() -> Self {
        Self::Black
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Config {
    #[serde(default = "default_true")]
    pub monitoring_enabled: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(default)]
    pub cat_theme: CatThemeConfig,
    #[serde(default)]
    pub error_log_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            monitoring_enabled: true,
            notifications_enabled: true,
            cat_theme: CatThemeConfig::White,
            error_log_enabled: false,
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        exe.with_file_name("kakusunya_config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::path(), json);
        }
    }
}
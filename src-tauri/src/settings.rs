use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::vault::VaultManager;

fn default_clipboard_clear_seconds() -> u64 {
    30
}

fn default_mask_username() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub close_to_tray: bool,
    pub auto_lock_minutes: u64,
    #[serde(default = "default_clipboard_clear_seconds")]
    pub clipboard_clear_seconds: u64,
    #[serde(default = "default_mask_username")]
    pub mask_username_in_list: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            auto_lock_minutes: 5,
            clipboard_clear_seconds: 30,
            mask_username_in_list: true,
        }
    }
}

pub struct SettingsManager {
    path: PathBuf,
    current: Mutex<AppSettings>,
}

impl SettingsManager {
    pub fn new() -> AppResult<Self> {
        let dir = VaultManager::default_data_dir()?;
        let path = dir.join("settings.json");
        let loaded = if path.exists() {
            match fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str::<AppSettings>(&raw).unwrap_or_default(),
                Err(_) => AppSettings::default(),
            }
        } else {
            AppSettings::default()
        };

        Ok(Self {
            path,
            current: Mutex::new(loaded),
        })
    }

    pub fn get(&self) -> AppResult<AppSettings> {
        let guard = self
            .current
            .lock()
            .map_err(|_| AppError::InternalError("settings_mutex_poisoned".to_string()))?;
        Ok(guard.clone())
    }

    pub fn save(&self, mut next: AppSettings) -> AppResult<AppSettings> {
        if !matches!(next.auto_lock_minutes, 0 | 1 | 5 | 15 | 30) {
            next.auto_lock_minutes = 5;
        }
        next.clipboard_clear_seconds = next.clipboard_clear_seconds.clamp(10, 120);

        let json = serde_json::to_string_pretty(&next)
            .map_err(|e| AppError::InternalError(e.to_string()))?;
        fs::write(&self.path, json)?;

        let mut guard = self
            .current
            .lock()
            .map_err(|_| AppError::InternalError("settings_mutex_poisoned".to_string()))?;
        *guard = next.clone();
        Ok(next)
    }
}

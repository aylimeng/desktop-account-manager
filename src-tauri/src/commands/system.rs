use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::Serialize;
use tauri::State;

use crate::backup::{export_ambackup, export_encrypted_db, import_ambackup, ImportBackupResult};
use crate::clipboard::ClipboardManager;
use crate::error::{AppError, ErrorPayload};
use crate::settings::{AppSettings, SettingsManager};
use crate::vault::VaultManager;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardStatus {
    pub remaining_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultInfo {
    pub vault_path: String,
    pub file_size_bytes: u64,
    pub account_count: i64,
}

#[tauri::command]
pub fn clipboard_status(clipboard: State<'_, ClipboardManager>) -> ClipboardStatus {
    ClipboardStatus {
        remaining_seconds: clipboard.remaining_seconds(),
    }
}

#[tauri::command]
pub fn clipboard_clear_now(clipboard: State<'_, ClipboardManager>) -> Result<bool, ErrorPayload> {
    clipboard.clear_if_matches().map_err(Into::into)
}

#[tauri::command]
pub fn settings_get(settings: State<'_, SettingsManager>) -> Result<AppSettings, ErrorPayload> {
    settings.get().map_err(Into::into)
}

#[tauri::command]
pub fn settings_save(
    settings: State<'_, SettingsManager>,
    input: AppSettings,
) -> Result<AppSettings, ErrorPayload> {
    settings.save(input).map_err(Into::into)
}

#[tauri::command]
pub fn vault_info(vault: State<'_, VaultManager>) -> Result<VaultInfo, ErrorPayload> {
    vault
        .with_unlocked(|v| {
            let file_size_bytes = fs::metadata(&v.vault_path).map(|m| m.len()).unwrap_or(0);
            let account_count: i64 = v.conn.query_row(
                "SELECT COUNT(*) FROM accounts WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )?;
            Ok(VaultInfo {
                vault_path: v.vault_path.to_string_lossy().to_string(),
                file_size_bytes,
                account_count,
            })
        })
        .map_err(Into::into)
}

#[tauri::command]
pub fn vault_open_folder(vault: State<'_, VaultManager>) -> Result<(), ErrorPayload> {
    let status = vault.status().map_err(ErrorPayload::from)?;
    let path = PathBuf::from(&status.vault_path);
    let folder = path
        .parent()
        .ok_or_else(|| ErrorPayload::from(AppError::IoError("invalid_vault_parent".to_string())))?;

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(folder)
            .spawn()
            .map_err(|e| ErrorPayload::from(AppError::IoError(e.to_string())))?;
    }
    Ok(())
}

#[tauri::command]
pub fn vault_migrate_path(
    vault: State<'_, VaultManager>,
    target_dir: String,
) -> Result<String, ErrorPayload> {
    let dest_dir = PathBuf::from(target_dir.trim());
    if dest_dir.as_os_str().is_empty() {
        return Err(ErrorPayload::from(AppError::ValidationFailed(
            "目标目录不能为空。".to_string(),
        )));
    }
    let dest_file = dest_dir.join("vault.db");
    vault
        .with_unlocked(|v| export_encrypted_db(v, &dest_file))
        .map_err(ErrorPayload::from)?;
    Ok(dest_file.to_string_lossy().to_string())
}

#[tauri::command]
pub fn backup_export_db(
    vault: State<'_, VaultManager>,
    dest_path: String,
) -> Result<(), ErrorPayload> {
    vault
        .with_unlocked(|v| export_encrypted_db(v, PathBuf::from(dest_path).as_path()))
        .map_err(Into::into)
}

#[tauri::command]
pub fn backup_export_ambackup(
    vault: State<'_, VaultManager>,
    dest_path: String,
    backup_password: String,
) -> Result<(), ErrorPayload> {
    vault
        .with_unlocked(|v| export_ambackup(v, PathBuf::from(dest_path).as_path(), &backup_password))
        .map_err(Into::into)
}

#[tauri::command]
pub fn backup_import_ambackup(
    vault: State<'_, VaultManager>,
    src_path: String,
    backup_password: String,
    overwrite_duplicates: bool,
) -> Result<ImportBackupResult, ErrorPayload> {
    vault
        .with_unlocked(|v| {
            import_ambackup(
                v,
                PathBuf::from(src_path).as_path(),
                &backup_password,
                overwrite_duplicates,
            )
        })
        .map_err(Into::into)
}

use tauri::{AppHandle, State};

use crate::clipboard::ClipboardManager;
use crate::error::AppResult;
use crate::tray::update_tray_tooltip;
use crate::vault::{VaultManager, VaultStatus};

#[tauri::command]
pub fn vault_status(manager: State<'_, VaultManager>) -> AppResult<VaultStatus> {
    manager.status()
}

#[tauri::command]
pub fn vault_create(
    app: AppHandle,
    manager: State<'_, VaultManager>,
    master_password: String,
    custom_path: Option<String>,
) -> AppResult<VaultStatus> {
    let status = manager.create_vault(master_password, custom_path)?;
    update_tray_tooltip(&app, status.unlocked);
    Ok(status)
}

#[tauri::command]
pub fn vault_unlock(
    app: AppHandle,
    manager: State<'_, VaultManager>,
    master_password: String,
    custom_path: Option<String>,
) -> AppResult<VaultStatus> {
    let status = manager.unlock_vault(master_password, custom_path)?;
    update_tray_tooltip(&app, status.unlocked);
    Ok(status)
}

#[tauri::command]
pub fn vault_lock(
    app: AppHandle,
    manager: State<'_, VaultManager>,
    clipboard: State<'_, ClipboardManager>,
) -> AppResult<VaultStatus> {
    let _ = clipboard.clear_if_matches();
    let status = manager.lock_vault()?;
    update_tray_tooltip(&app, false);
    Ok(status)
}

#[tauri::command]
pub fn vault_change_password(
    manager: State<'_, VaultManager>,
    old_password: String,
    new_password: String,
) -> AppResult<()> {
    manager.change_master_password(old_password, new_password)
}

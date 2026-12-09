use tauri::{AppHandle, State};
use zeroize::Zeroizing;

use crate::account::{
    delete_account, get_account, list_accounts, restore_account, reveal_account_password,
    save_account, AccountItem, AccountListQuery, DeleteAccountInput, SaveAccountInput,
    SaveAccountResult,
};
use crate::clipboard::{ClipboardManager, CLIPBOARD_TTL_SECS};
use crate::error::ErrorPayload;
use crate::launcher::{launch_account_app, open_account_url};
use crate::settings::SettingsManager;
use crate::vault::VaultManager;

#[tauri::command]
pub fn account_list(
    vault: State<'_, VaultManager>,
    query: Option<AccountListQuery>,
) -> Result<Vec<AccountItem>, ErrorPayload> {
    vault
        .with_unlocked(|v| list_accounts(&v.conn, query.unwrap_or_default()))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_get(
    vault: State<'_, VaultManager>,
    id: i64,
) -> Result<AccountItem, ErrorPayload> {
    vault
        .with_unlocked(|v| get_account(&v.conn, id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_save(
    vault: State<'_, VaultManager>,
    input: SaveAccountInput,
) -> Result<SaveAccountResult, ErrorPayload> {
    vault
        .with_unlocked(|v| save_account(v, input))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_delete(
    vault: State<'_, VaultManager>,
    input: DeleteAccountInput,
) -> Result<(), ErrorPayload> {
    vault
        .with_unlocked(|v| delete_account(&v.conn, input))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_restore(
    vault: State<'_, VaultManager>,
    id: i64,
) -> Result<AccountItem, ErrorPayload> {
    vault
        .with_unlocked(|v| restore_account(&v.conn, id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_reveal_password(
    vault: State<'_, VaultManager>,
    id: i64,
) -> Result<String, ErrorPayload> {
    vault
        .with_unlocked(|v| reveal_account_password(v, id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_open_url(
    vault: State<'_, VaultManager>,
    id: i64,
) -> Result<String, ErrorPayload> {
    vault
        .with_unlocked(|v| open_account_url(v, id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_launch_app(
    vault: State<'_, VaultManager>,
    id: i64,
) -> Result<String, ErrorPayload> {
    vault
        .with_unlocked(|v| launch_account_app(v, id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_copy_username(
    vault: State<'_, VaultManager>,
    clipboard: State<'_, ClipboardManager>,
    id: i64,
) -> Result<(), ErrorPayload> {
    let item = vault
        .with_unlocked(|v| get_account(&v.conn, id))
        .map_err(ErrorPayload::from)?;
    clipboard
        .copy_plain_text(&item.username)
        .map_err(Into::into)
}

#[tauri::command]
pub fn account_copy_password(
    app: AppHandle,
    vault: State<'_, VaultManager>,
    clipboard: State<'_, ClipboardManager>,
    settings: State<'_, SettingsManager>,
    id: i64,
) -> Result<u64, ErrorPayload> {
    let secret = vault
        .with_unlocked(|v| reveal_account_password(v, id).map(Zeroizing::new))
        .map_err(ErrorPayload::from)?;
    let ttl = settings
        .get()
        .map(|s| s.clipboard_clear_seconds.clamp(10, 120))
        .unwrap_or(CLIPBOARD_TTL_SECS);
    clipboard
        .copy_password_with_ttl(app, secret, ttl)
        .map_err(ErrorPayload::from)?;
    Ok(ttl)
}

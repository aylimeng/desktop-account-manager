use tauri::State;

use crate::category::{
    delete_category, list_categories, save_category, CategoryItem, DeleteCategoryInput,
    SaveCategoryInput,
};
use crate::error::ErrorPayload;
use crate::vault::VaultManager;

#[tauri::command]
pub fn category_list(vault: State<'_, VaultManager>) -> Result<Vec<CategoryItem>, ErrorPayload> {
    vault
        .with_unlocked(|v| list_categories(&v.conn))
        .map_err(Into::into)
}

#[tauri::command]
pub fn category_save(
    vault: State<'_, VaultManager>,
    input: SaveCategoryInput,
) -> Result<CategoryItem, ErrorPayload> {
    vault
        .with_unlocked(|v| save_category(&v.conn, input))
        .map_err(Into::into)
}

#[tauri::command]
pub fn category_delete(
    vault: State<'_, VaultManager>,
    input: DeleteCategoryInput,
) -> Result<(), ErrorPayload> {
    vault
        .with_unlocked(|v| delete_category(&v.conn, input))
        .map_err(Into::into)
}

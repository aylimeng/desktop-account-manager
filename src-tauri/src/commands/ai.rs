use tauri::State;

use crate::ai_sync::adapters::get_adapter;
use crate::ai_sync::{
    build_ai_overview, build_http_client, get_ai_config, list_snapshot_history,
    prepare_sync_context, record_sync_snapshot, save_ai_config, AiOverviewCard, AiSyncConfigItem,
    AiUsageSnapshot, AiUsageSnapshotDraft, BillingMode, SaveAiConfigInput, SyncStatus,
};
use crate::error::{AppError, ErrorPayload};
use crate::vault::VaultManager;

#[tauri::command]
pub fn ai_config_get(
    vault: State<'_, VaultManager>,
    account_id: i64,
) -> Result<AiSyncConfigItem, ErrorPayload> {
    vault
        .with_unlocked(|v| get_ai_config(&v.conn, account_id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn ai_config_save(
    vault: State<'_, VaultManager>,
    input: SaveAiConfigInput,
) -> Result<AiSyncConfigItem, ErrorPayload> {
    vault
        .with_unlocked(|v| save_ai_config(v, input))
        .map_err(Into::into)
}

#[tauri::command]
pub async fn ai_sync_account(
    vault: State<'_, VaultManager>,
    account_id: i64,
) -> Result<AiUsageSnapshot, ErrorPayload> {
    let ctx = vault
        .with_unlocked(|v| prepare_sync_context(v, account_id))
        .map_err(ErrorPayload::from)?;

    let draft = if let Some(ref key) = ctx.api_key {
        let client = build_http_client().map_err(ErrorPayload::from)?;
        let adapter = get_adapter(&ctx.ai_platform);
        adapter
            .fetch_usage(&client, key, ctx.manual_note.as_deref())
            .await
    } else {
        AiUsageSnapshotDraft {
            billing_mode: BillingMode::Unsupported,
            used_amount: None,
            remaining_amount: None,
            total_amount: None,
            unit: None,
            sync_status: SyncStatus::Unsupported,
            error_message: Some("未配置 API Key，已保留手动额度备注。".to_string()),
        }
    };

    vault
        .with_unlocked(|v| record_sync_snapshot(&v.conn, &ctx, draft))
        .map_err(Into::into)
}

#[tauri::command]
pub async fn ai_sync_all(
    vault: State<'_, VaultManager>,
) -> Result<Vec<AiUsageSnapshot>, ErrorPayload> {
    let ids: Vec<i64> = vault
        .with_unlocked(|v| {
            let mut stmt = v
                .conn
                .prepare("SELECT id FROM accounts WHERE is_ai = 1 AND deleted_at IS NULL")?;
            let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
            let mut out = Vec::new();
            for id in rows {
                out.push(id?);
            }
            Ok::<_, AppError>(out)
        })
        .map_err(ErrorPayload::from)?;

    let client = build_http_client().map_err(ErrorPayload::from)?;
    let mut results = Vec::new();

    for account_id in ids {
        let ctx = vault
            .with_unlocked(|v| prepare_sync_context(v, account_id))
            .map_err(ErrorPayload::from)?;

        let draft = if let Some(ref key) = ctx.api_key {
            let adapter = get_adapter(&ctx.ai_platform);
            adapter
                .fetch_usage(&client, key, ctx.manual_note.as_deref())
                .await
        } else {
            AiUsageSnapshotDraft {
                billing_mode: BillingMode::Unsupported,
                used_amount: None,
                remaining_amount: None,
                total_amount: None,
                unit: None,
                sync_status: SyncStatus::Unsupported,
                error_message: Some("未配置 API Key，已保留手动额度备注。".to_string()),
            }
        };

        let snap = vault
            .with_unlocked(|v| record_sync_snapshot(&v.conn, &ctx, draft))
            .map_err(ErrorPayload::from)?;
        results.push(snap);
    }

    Ok(results)
}

#[tauri::command]
pub fn ai_snapshot_history(
    vault: State<'_, VaultManager>,
    account_id: i64,
) -> Result<Vec<AiUsageSnapshot>, ErrorPayload> {
    vault
        .with_unlocked(|v| list_snapshot_history(&v.conn, account_id))
        .map_err(Into::into)
}

#[tauri::command]
pub fn ai_overview(vault: State<'_, VaultManager>) -> Result<Vec<AiOverviewCard>, ErrorPayload> {
    vault
        .with_unlocked(|v| build_ai_overview(&v.conn))
        .map_err(Into::into)
}

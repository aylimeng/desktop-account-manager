pub mod adapters;

use std::collections::HashMap;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::{decrypt_field, encrypt_field};
use crate::error::{AppError, AppResult};
use crate::vault::UnlockedVault;

use self::adapters::get_adapter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingMode {
    Balance,
    Token,
    Quota,
    Unsupported,
}

impl BillingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Balance => "balance",
            Self::Token => "token",
            Self::Quota => "quota",
            Self::Unsupported => "unsupported",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "balance" => Self::Balance,
            "token" => Self::Token,
            "quota" => Self::Quota,
            _ => Self::Unsupported,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncStatus {
    Success,
    Unsupported,
    Error,
}

impl SyncStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Unsupported => "unsupported",
            Self::Error => "error",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "success" => Self::Success,
            "unsupported" => Self::Unsupported,
            _ => Self::Error,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiUsageSnapshot {
    pub id: i64,
    pub account_id: i64,
    pub platform_name: String,
    pub ai_platform: String,
    pub billing_mode: BillingMode,
    pub used_amount: Option<f64>,
    pub remaining_amount: Option<f64>,
    pub total_amount: Option<f64>,
    pub unit: Option<String>,
    pub sync_status: SyncStatus,
    pub error_message: Option<String>,
    pub manual_note: Option<String>,
    pub synced_at: String,
}

#[derive(Debug, Clone)]
pub struct AiUsageSnapshotDraft {
    pub billing_mode: BillingMode,
    pub used_amount: Option<f64>,
    pub remaining_amount: Option<f64>,
    pub total_amount: Option<f64>,
    pub unit: Option<String>,
    pub sync_status: SyncStatus,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSyncConfigItem {
    pub account_id: i64,
    pub enabled: bool,
    pub has_credential: bool,
    pub manual_note: Option<String>,
    pub last_sync_at: Option<String>,
    pub last_sync_status: Option<String>,
    pub last_sync_error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAiConfigInput {
    pub account_id: i64,
    pub enabled: bool,
    pub api_key: Option<String>,
    pub manual_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiOverviewCard {
    pub ai_platform: String,
    pub label: String,
    pub account_count: i64,
    pub total_remaining: Option<f64>,
    pub unit: Option<String>,
    pub latest_sync_at: Option<String>,
    pub status: SyncStatus,
    pub status_message: Option<String>,
}

#[async_trait::async_trait]
pub trait AiUsageAdapter: Send + Sync {
    fn platform_id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn console_url(&self) -> &'static str;
    async fn fetch_usage(
        &self,
        client: &reqwest::Client,
        api_key: &str,
        manual_note: Option<&str>,
    ) -> AiUsageSnapshotDraft;
}

pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, "***")
}

pub fn ensure_ai_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS ai_usage_snapshots (
            id INTEGER PRIMARY KEY,
            account_id INTEGER NOT NULL REFERENCES accounts(id),
            ai_platform TEXT NOT NULL,
            billing_mode TEXT NOT NULL,
            used_amount REAL,
            remaining_amount REAL,
            total_amount REAL,
            unit TEXT,
            sync_status TEXT NOT NULL,
            error_message TEXT,
            manual_note TEXT,
            synced_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_ai_snapshots_account_time
            ON ai_usage_snapshots(account_id, synced_at DESC);",
    )?;
    Ok(())
}

pub fn build_http_client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::InternalError(format!("http_client_init_failed: {}", e)))
}

pub fn get_ai_config(conn: &Connection, account_id: i64) -> AppResult<AiSyncConfigItem> {
    let row = conn
        .query_row(
            "SELECT account_id, enabled, credential_enc, extra, last_sync_at, last_sync_status, last_sync_error
             FROM ai_sync_config WHERE account_id = ?1",
            params![account_id],
            |r| {
                let cred: Option<String> = r.get(2)?;
                Ok(AiSyncConfigItem {
                    account_id: r.get(0)?,
                    enabled: r.get::<_, i64>(1)? != 0,
                    has_credential: cred.as_deref().map(|s| !s.is_empty()).unwrap_or(false),
                    manual_note: r.get(3)?,
                    last_sync_at: r.get(4)?,
                    last_sync_status: r.get(5)?,
                    last_sync_error: r.get(6)?,
                })
            },
        )
        .optional()?;

    Ok(row.unwrap_or(AiSyncConfigItem {
        account_id,
        enabled: true,
        has_credential: false,
        manual_note: None,
        last_sync_at: None,
        last_sync_status: None,
        last_sync_error: None,
    }))
}

pub fn save_ai_config(vault: &UnlockedVault, input: SaveAiConfigInput) -> AppResult<AiSyncConfigItem> {
    ensure_ai_schema(&vault.conn)?;
    let existing_cred: Option<String> = vault
        .conn
        .query_row(
            "SELECT credential_enc FROM ai_sync_config WHERE account_id = ?1",
            params![input.account_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();

    let next_cred = match input.api_key {
        Some(key) if !key.trim().is_empty() => {
            let zero_key = Zeroizing::new(key.trim().to_string());
            Some(encrypt_field(&vault.keys.field_key, &zero_key)?)
        }
        _ => existing_cred,
    };

    let manual_note = input.manual_note.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });

    vault.conn.execute(
        "INSERT INTO ai_sync_config (account_id, enabled, credential_enc, extra)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(account_id) DO UPDATE SET
           enabled = excluded.enabled,
           credential_enc = excluded.credential_enc,
           extra = excluded.extra",
        params![
            input.account_id,
            if input.enabled { 1 } else { 0 },
            next_cred,
            manual_note
        ],
    )?;

    get_ai_config(&vault.conn, input.account_id)
}

pub struct PreparedSyncContext {
    pub account_id: i64,
    pub platform_name: String,
    pub ai_platform: String,
    pub api_key: Option<Zeroizing<String>>,
    pub manual_note: Option<String>,
}

pub fn prepare_sync_context(vault: &UnlockedVault, account_id: i64) -> AppResult<PreparedSyncContext> {
    ensure_ai_schema(&vault.conn)?;
    let (platform_name, ai_platform_opt): (String, Option<String>) = vault
        .conn
        .query_row(
            "SELECT platform_name, ai_platform FROM accounts WHERE id = ?1 AND deleted_at IS NULL",
            params![account_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::ValidationFailed("账号不存在。".to_string()))?;

    let ai_platform = ai_platform_opt
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "openai".to_string());

    let cfg: Option<(Option<String>, Option<String>)> = vault
        .conn
        .query_row(
            "SELECT credential_enc, extra FROM ai_sync_config WHERE account_id = ?1",
            params![account_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let (cred_enc, manual_note) = cfg.unwrap_or((None, None));
    let api_key = match cred_enc {
        Some(enc) if !enc.is_empty() => Some(decrypt_field(&vault.keys.field_key, &enc)?),
        _ => None,
    };

    Ok(PreparedSyncContext {
        account_id,
        platform_name,
        ai_platform,
        api_key,
        manual_note,
    })
}

pub fn record_sync_snapshot(
    conn: &Connection,
    ctx: &PreparedSyncContext,
    draft: AiUsageSnapshotDraft,
) -> AppResult<AiUsageSnapshot> {
    ensure_ai_schema(conn)?;
    let synced_at = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO ai_usage_snapshots (
            account_id, ai_platform, billing_mode, used_amount, remaining_amount,
            total_amount, unit, sync_status, error_message, manual_note, synced_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            ctx.account_id,
            ctx.ai_platform,
            draft.billing_mode.as_str(),
            draft.used_amount,
            draft.remaining_amount,
            draft.total_amount,
            draft.unit,
            draft.sync_status.as_str(),
            draft.error_message,
            ctx.manual_note,
            synced_at
        ],
    )?;
    let snap_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO ai_sync_config (account_id, enabled, extra, last_sync_at, last_sync_status, last_sync_error)
         VALUES (?1, 1, ?2, ?3, ?4, ?5)
         ON CONFLICT(account_id) DO UPDATE SET
           last_sync_at = excluded.last_sync_at,
           last_sync_status = excluded.last_sync_status,
           last_sync_error = excluded.last_sync_error",
        params![
            ctx.account_id,
            ctx.manual_note,
            synced_at,
            draft.sync_status.as_str(),
            draft.error_message
        ],
    )?;

    Ok(AiUsageSnapshot {
        id: snap_id,
        account_id: ctx.account_id,
        platform_name: ctx.platform_name.clone(),
        ai_platform: ctx.ai_platform.clone(),
        billing_mode: draft.billing_mode,
        used_amount: draft.used_amount,
        remaining_amount: draft.remaining_amount,
        total_amount: draft.total_amount,
        unit: draft.unit,
        sync_status: draft.sync_status,
        error_message: draft.error_message,
        manual_note: ctx.manual_note.clone(),
        synced_at,
    })
}

pub fn list_snapshot_history(conn: &Connection, account_id: i64) -> AppResult<Vec<AiUsageSnapshot>> {
    ensure_ai_schema(conn)?;
    let mut stmt = conn.prepare(
        "SELECT s.id, s.account_id, a.platform_name, s.ai_platform, s.billing_mode,
                s.used_amount, s.remaining_amount, s.total_amount, s.unit,
                s.sync_status, s.error_message, s.manual_note, s.synced_at
         FROM ai_usage_snapshots s
         INNER JOIN accounts a ON a.id = s.account_id
         WHERE s.account_id = ?1
         ORDER BY s.synced_at DESC, s.id DESC
         LIMIT 20",
    )?;

    let rows = stmt.query_map(params![account_id], |row| {
        let mode_str: String = row.get(4)?;
        let status_str: String = row.get(9)?;
        Ok(AiUsageSnapshot {
            id: row.get(0)?,
            account_id: row.get(1)?,
            platform_name: row.get(2)?,
            ai_platform: row.get(3)?,
            billing_mode: BillingMode::from_str(&mode_str),
            used_amount: row.get(5)?,
            remaining_amount: row.get(6)?,
            total_amount: row.get(7)?,
            unit: row.get(8)?,
            sync_status: SyncStatus::from_str(&status_str),
            error_message: row.get(10)?,
            manual_note: row.get(11)?,
            synced_at: row.get(12)?,
        })
    })?;

    let mut out = Vec::new();
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn build_ai_overview(conn: &Connection) -> AppResult<Vec<AiOverviewCard>> {
    ensure_ai_schema(conn)?;
    let mut stmt = conn.prepare(
        "SELECT a.id, COALESCE(NULLIF(a.ai_platform, ''), 'openai') AS plat
         FROM accounts a
         WHERE a.is_ai = 1 AND a.deleted_at IS NULL",
    )?;

    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut grouped: HashMap<String, Vec<i64>> = HashMap::new();
    for r in rows {
        let (acc_id, plat) = r?;
        grouped.entry(plat).or_default().push(acc_id);
    }

    let ordered_platforms = ["openai", "claude", "gemini", "deepseek", "doubao", "muse"];
    let mut cards = Vec::new();

    for plat in ordered_platforms {
        let adapter = get_adapter(plat);
        let acc_ids = grouped.remove(plat).unwrap_or_default();
        if acc_ids.is_empty() {
            continue;
        }

        let mut total_remaining: Option<f64> = None;
        let mut unit: Option<String> = None;
        let mut latest_sync_at: Option<String> = None;
        let mut status = SyncStatus::Unsupported;
        let mut status_message: Option<String> = None;

        for acc_id in &acc_ids {
            let latest = list_snapshot_history(conn, *acc_id)?.into_iter().next();
            if let Some(snap) = latest {
                if let Some(rem) = snap.remaining_amount {
                    total_remaining = Some(total_remaining.unwrap_or(0.0) + rem);
                }
                if unit.is_none() {
                    unit = snap.unit.clone();
                }
                if latest_sync_at.as_deref().unwrap_or("") < snap.synced_at.as_str() {
                    latest_sync_at = Some(snap.synced_at.clone());
                    status = snap.sync_status;
                    status_message = snap.error_message.clone().or(snap.manual_note.clone());
                }
            }
        }

        cards.push(AiOverviewCard {
            ai_platform: plat.to_string(),
            label: adapter.label().to_string(),
            account_count: acc_ids.len() as i64,
            total_remaining,
            unit,
            latest_sync_at,
            status,
            status_message,
        });
    }

    Ok(cards)
}

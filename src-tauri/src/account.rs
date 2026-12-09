use std::path::Path;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::{decrypt_field, encrypt_field};
use crate::error::{AppError, AppResult};
use crate::vault::UnlockedVault;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountListQuery {
    pub category_id: Option<i64>,
    pub favorite_only: Option<bool>,
    pub ai_only: Option<bool>,
    pub trash_only: Option<bool>,
    pub search: Option<String>,
    pub sort_by: Option<String>,
}

/// 列表与详情展示结构（严格禁止包含 password_enc 或明文密码）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountItem {
    pub id: i64,
    pub category_id: i64,
    pub category_name: String,
    pub category_color: Option<String>,
    pub category_icon: Option<String>,
    pub platform_name: String,
    pub url: Option<String>,
    pub username: String,
    pub app_path: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<String>,
    pub is_favorite: bool,
    pub is_ai: bool,
    pub ai_platform: Option<String>,
    pub last_login_at: Option<String>,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAccountInput {
    pub id: Option<i64>,
    pub category_id: i64,
    pub platform_name: String,
    pub url: Option<String>,
    pub username: String,
    pub password: Option<String>,
    pub app_path: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<String>,
    pub is_favorite: bool,
    pub is_ai: bool,
    pub ai_platform: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAccountResult {
    pub account: AccountItem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_path_warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAccountInput {
    pub id: i64,
    pub permanent: Option<bool>,
}

fn normalize_opt_str(val: Option<String>) -> Option<String> {
    val.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    })
}

/// 自动补全 https:// 并校验网址基本合法性
fn normalize_and_validate_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::UrlInvalid);
    }
    if trimmed.contains(char::is_whitespace) {
        return Err(AppError::UrlInvalid);
    }

    let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.contains("://") {
        return Err(AppError::UrlInvalid);
    } else {
        format!("https://{}", trimmed)
    };

    let after_scheme = normalized
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    let host = after_scheme.split('/').next().unwrap_or("");
    let host_no_port = host.split(':').next().unwrap_or("");

    if host_no_port.is_empty() || !host_no_port.contains('.') && host_no_port != "localhost" {
        return Err(AppError::UrlInvalid);
    }

    Ok(normalized)
}

fn map_account_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AccountItem> {
    Ok(AccountItem {
        id: row.get(0)?,
        category_id: row.get(1)?,
        category_name: row.get(2)?,
        category_color: row.get(3)?,
        category_icon: row.get(4)?,
        platform_name: row.get(5)?,
        url: row.get(6)?,
        username: row.get(7)?,
        app_path: row.get(8)?,
        notes: row.get(9)?,
        tags: row.get(10)?,
        is_favorite: row.get::<_, i64>(11)? != 0,
        is_ai: row.get::<_, i64>(12)? != 0,
        ai_platform: row.get(13)?,
        last_login_at: row.get(14)?,
        deleted_at: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
    })
}

const ACCOUNT_SELECT_PREFIX: &str = "
    SELECT a.id, a.category_id, c.name, c.color, c.icon,
           a.platform_name, a.url, a.username, a.app_path,
           a.notes, a.tags, a.is_favorite, a.is_ai, a.ai_platform,
           a.last_login_at, a.deleted_at, a.created_at, a.updated_at
    FROM accounts a
    INNER JOIN categories c ON c.id = a.category_id
";

pub fn list_accounts(conn: &Connection, query: AccountListQuery) -> AppResult<Vec<AccountItem>> {
    let mut conditions: Vec<String> = Vec::new();
    let mut sql_params: Vec<rusqlite::types::Value> = Vec::new();

    if query.trash_only.unwrap_or(false) {
        conditions.push("a.deleted_at IS NOT NULL".to_string());
    } else {
        conditions.push("a.deleted_at IS NULL".to_string());
    }

    if let Some(cat_id) = query.category_id {
        sql_params.push(rusqlite::types::Value::Integer(cat_id));
        conditions.push(format!("a.category_id = ?{}", sql_params.len()));
    }

    if query.favorite_only.unwrap_or(false) {
        conditions.push("a.is_favorite = 1".to_string());
    }

    if query.ai_only.unwrap_or(false) {
        conditions.push("a.is_ai = 1".to_string());
    }

    if let Some(search_raw) = query.search {
        let kw = search_raw.trim();
        if !kw.is_empty() {
            let pattern = format!("%{}%", kw);
            sql_params.push(rusqlite::types::Value::Text(pattern));
            let idx = sql_params.len();
            // 仅搜索平台名、用户名、备注、标签，绝不搜索密码
            conditions.push(format!(
                "(a.platform_name LIKE ?{0} OR a.username LIKE ?{0} OR COALESCE(a.notes, '') LIKE ?{0} OR COALESCE(a.tags, '') LIKE ?{0})",
                idx
            ));
        }
    }

    let order_clause = match query.sort_by.as_deref() {
        Some("platform_name") => "ORDER BY LOWER(a.platform_name) ASC, a.id DESC",
        Some("created_at") => "ORDER BY a.created_at DESC, a.id DESC",
        _ => "ORDER BY a.is_favorite DESC, COALESCE(a.last_login_at, '') DESC, a.updated_at DESC, a.id DESC",
    };

    let sql = format!(
        "{} WHERE {} {}",
        ACCOUNT_SELECT_PREFIX,
        conditions.join(" AND "),
        order_clause
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(sql_params), map_account_row)?;

    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

pub fn get_account(conn: &Connection, id: i64) -> AppResult<AccountItem> {
    let sql = format!("{} WHERE a.id = ?1 LIMIT 1", ACCOUNT_SELECT_PREFIX);
    conn.query_row(&sql, params![id], map_account_row)
        .optional()?
        .ok_or_else(|| AppError::ValidationFailed("账号记录不存在。".to_string()))
}

pub fn save_account(vault: &UnlockedVault, input: SaveAccountInput) -> AppResult<SaveAccountResult> {
    let platform_name = input.platform_name.trim().to_string();
    if platform_name.is_empty() {
        return Err(AppError::ValidationFailed("平台名称不能为空。".to_string()));
    }

    let username = input.username.trim().to_string();
    if username.is_empty() {
        return Err(AppError::ValidationFailed("用户名/账号不能为空。".to_string()));
    }

    let url = match normalize_opt_str(input.url) {
        Some(u) => Some(normalize_and_validate_url(&u)?),
        None => None,
    };

    let app_path = normalize_opt_str(input.app_path);
    if url.is_none() && app_path.is_none() {
        return Err(AppError::ValidationFailed(
            "网址和桌面程序路径至少填写一项。".to_string(),
        ));
    }

    let app_path_warning = app_path.as_ref().and_then(|p| {
        if Path::new(p).exists() {
            None
        } else {
            Some(format!("桌面程序路径不存在：{}（已保留保存）", p))
        }
    });

    let cat_exists: Option<i64> = vault
        .conn
        .query_row(
            "SELECT id FROM categories WHERE id = ?1",
            params![input.category_id],
            |row| row.get(0),
        )
        .optional()?;
    if cat_exists.is_none() {
        return Err(AppError::ValidationFailed("所选分类不存在。".to_string()));
    }

    let notes = normalize_opt_str(input.notes);
    let tags = normalize_opt_str(input.tags);
    let ai_platform = normalize_opt_str(input.ai_platform);
    let now = Utc::now().to_rfc3339();

    let saved_id = if let Some(id) = input.id {
        let existing_enc: Option<String> = vault
            .conn
            .query_row(
                "SELECT password_enc FROM accounts WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(old_enc) = existing_enc else {
            return Err(AppError::ValidationFailed("要编辑的账号不存在。".to_string()));
        };

        let new_enc = match input.password {
            Some(pw) if !pw.is_empty() => {
                let pw_zero = Zeroizing::new(pw);
                encrypt_field(&vault.keys.field_key, &pw_zero)?
            }
            _ => old_enc,
        };

        vault.conn.execute(
            "UPDATE accounts
             SET category_id = ?1, platform_name = ?2, url = ?3, username = ?4,
                 password_enc = ?5, app_path = ?6, notes = ?7, tags = ?8,
                 is_favorite = ?9, is_ai = ?10, ai_platform = ?11, updated_at = ?12
             WHERE id = ?13",
            params![
                input.category_id,
                platform_name,
                url,
                username,
                new_enc,
                app_path,
                notes,
                tags,
                if input.is_favorite { 1 } else { 0 },
                if input.is_ai { 1 } else { 0 },
                ai_platform,
                now,
                id
            ],
        )?;
        id
    } else {
        let pw = input
            .password
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::ValidationFailed("新增账号时密码不能为空。".to_string()))?;
        let pw_zero = Zeroizing::new(pw);
        let password_enc = encrypt_field(&vault.keys.field_key, &pw_zero)?;

        vault.conn.execute(
            "INSERT INTO accounts (
                category_id, platform_name, url, username, password_enc,
                app_path, notes, tags, is_favorite, is_ai, ai_platform,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
            params![
                input.category_id,
                platform_name,
                url,
                username,
                password_enc,
                app_path,
                notes,
                tags,
                if input.is_favorite { 1 } else { 0 },
                if input.is_ai { 1 } else { 0 },
                ai_platform,
                now
            ],
        )?;
        vault.conn.last_insert_rowid()
    };

    let account = get_account(&vault.conn, saved_id)?;
    Ok(SaveAccountResult {
        account,
        app_path_warning,
    })
}

pub fn delete_account(conn: &Connection, input: DeleteAccountInput) -> AppResult<()> {
    if input.permanent.unwrap_or(false) {
        conn.execute("DELETE FROM ai_usage WHERE account_id = ?1", params![input.id])?;
        conn.execute(
            "DELETE FROM ai_sync_config WHERE account_id = ?1",
            params![input.id],
        )?;
        let affected = conn.execute("DELETE FROM accounts WHERE id = ?1", params![input.id])?;
        if affected == 0 {
            return Err(AppError::ValidationFailed("账号记录不存在。".to_string()));
        }
    } else {
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE accounts SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now, input.id],
        )?;
        if affected == 0 {
            return Err(AppError::ValidationFailed("账号记录不存在或已在回收站中。".to_string()));
        }
    }
    Ok(())
}

pub fn restore_account(conn: &Connection, id: i64) -> AppResult<AccountItem> {
    let now = Utc::now().to_rfc3339();
    let affected = conn.execute(
        "UPDATE accounts SET deleted_at = NULL, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NOT NULL",
        params![now, id],
    )?;
    if affected == 0 {
        return Err(AppError::ValidationFailed("回收站中未找到该账号记录。".to_string()));
    }
    get_account(conn, id)
}

pub fn reveal_account_password(vault: &UnlockedVault, id: i64) -> AppResult<String> {
    let password_enc: String = vault
        .conn
        .query_row(
            "SELECT password_enc FROM accounts WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::ValidationFailed("账号记录不存在。".to_string()))?;

    let plain = decrypt_field(&vault.keys.field_key, &password_enc)?;
    Ok((*plain).clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::category::{delete_category, list_categories, save_category, DeleteCategoryInput, SaveCategoryInput};
    use crate::crypto::{compute_verifier, derive_keys, generate_salt};
    use crate::db::{init_schema, open_encrypted_db};

    fn setup_test_vault() -> (tempfile::TempDir, UnlockedVault) {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("test_vault.db");
        let salt = generate_salt();
        let keys = derive_keys("MasterPass#2026", &salt).expect("derive");
        let verifier = compute_verifier(&keys.db_key).expect("verifier");
        let conn = open_encrypted_db(&db_path, &keys.db_key).expect("open");
        init_schema(&conn, &hex::encode(salt), &verifier).expect("init");
        (
            dir,
            UnlockedVault {
                conn,
                keys,
                vault_path: db_path,
            },
        )
    }

    #[test]
    fn test_account_list_never_contains_password() {
        let (_dir, vault) = setup_test_vault();
        let cats = list_categories(&vault.conn).expect("cats");
        let ai_cat = cats.iter().find(|c| c.name == "AI").expect("AI cat");

        let secret = "SuperSecret!Pass#9988";
        save_account(
            &vault,
            SaveAccountInput {
                id: None,
                category_id: ai_cat.id,
                platform_name: "OpenAI".to_string(),
                url: Some("platform.openai.com".to_string()),
                username: "dev@example.com".to_string(),
                password: Some(secret.to_string()),
                app_path: None,
                notes: Some("API Console".to_string()),
                tags: Some("ai,llm".to_string()),
                is_favorite: true,
                is_ai: true,
                ai_platform: Some("openai".to_string()),
            },
        )
        .expect("save");

        let list = list_accounts(&vault.conn, AccountListQuery::default()).expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].url.as_deref(), Some("https://platform.openai.com"));

        let json = serde_json::to_string(&list).expect("serialize");
        assert!(!json.contains("password"));
        assert!(!json.contains("passwordEnc"));
        assert!(!json.contains(secret));

        let revealed = reveal_account_password(&vault, list[0].id).expect("reveal");
        assert_eq!(revealed, secret);
    }

    #[test]
    fn test_category_delete_migrates_accounts_to_other() {
        let (_dir, vault) = setup_test_vault();
        let custom = save_category(
            &vault.conn,
            SaveCategoryInput {
                id: None,
                name: "测试自定义".to_string(),
                icon: Some("folder".to_string()),
                color: Some("#3B82F6".to_string()),
                sort: None,
            },
        )
        .expect("create custom");

        save_account(
            &vault,
            SaveAccountInput {
                id: None,
                category_id: custom.id,
                platform_name: "DemoSite".to_string(),
                url: Some("https://example.com".to_string()),
                username: "user1".to_string(),
                password: Some("Pass1234!".to_string()),
                app_path: None,
                notes: None,
                tags: None,
                is_favorite: false,
                is_ai: false,
                ai_platform: None,
            },
        )
        .expect("save account");

        delete_category(
            &vault.conn,
            DeleteCategoryInput {
                id: custom.id,
                target_category_id: None,
            },
        )
        .expect("delete custom");

        let cats = list_categories(&vault.conn).expect("cats");
        assert!(cats.iter().all(|c| c.id != custom.id));
        let other = cats.iter().find(|c| c.name == "其他").expect("other");
        assert_eq!(other.account_count, 1);

        // 内置分类禁止删除
        let builtin_err = delete_category(
            &vault.conn,
            DeleteCategoryInput {
                id: other.id,
                target_category_id: None,
            },
        );
        assert!(builtin_err.is_err());
    }

    #[test]
    fn test_account_soft_delete_and_restore() {
        let (_dir, vault) = setup_test_vault();
        let cats = list_categories(&vault.conn).expect("cats");
        let saved = save_account(
            &vault,
            SaveAccountInput {
                id: None,
                category_id: cats[0].id,
                platform_name: "GitHub".to_string(),
                url: Some("github.com".to_string()),
                username: "octocat".to_string(),
                password: Some("OctoPass!123".to_string()),
                app_path: None,
                notes: None,
                tags: None,
                is_favorite: false,
                is_ai: false,
                ai_platform: None,
            },
        )
        .expect("save");

        delete_account(
            &vault.conn,
            DeleteAccountInput {
                id: saved.account.id,
                permanent: Some(false),
            },
        )
        .expect("soft delete");

        let active = list_accounts(&vault.conn, AccountListQuery::default()).expect("active");
        assert!(active.is_empty());

        let trash = list_accounts(
            &vault.conn,
            AccountListQuery {
                trash_only: Some(true),
                ..Default::default()
            },
        )
        .expect("trash");
        assert_eq!(trash.len(), 1);

        restore_account(&vault.conn, saved.account.id).expect("restore");
        let active_after = list_accounts(&vault.conn, AccountListQuery::default()).expect("active_after");
        assert_eq!(active_after.len(), 1);
    }
}

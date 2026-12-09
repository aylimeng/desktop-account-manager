use std::fs;
use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Utc;
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::ai_sync::{ensure_ai_schema, get_ai_config, save_ai_config, SaveAiConfigInput};
use crate::crypto::{decrypt_field, derive_keys, encrypt_field, generate_salt, parse_salt_hex};
use crate::error::{AppError, AppResult};
use crate::vault::UnlockedVault;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupEnvelope {
    format: String,
    salt: String,
    nonce: String,
    ciphertext: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupCategory {
    name: String,
    icon: Option<String>,
    color: Option<String>,
    is_builtin: bool,
    sort: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupAccount {
    category_name: String,
    platform_name: String,
    url: Option<String>,
    username: String,
    password: String,
    app_path: Option<String>,
    notes: Option<String>,
    tags: Option<String>,
    is_favorite: bool,
    is_ai: bool,
    ai_platform: Option<String>,
    ai_api_key: Option<String>,
    ai_manual_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupPayload {
    exported_at: String,
    categories: Vec<BackupCategory>,
    accounts: Vec<BackupAccount>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBackupResult {
    pub imported_count: usize,
    pub updated_count: usize,
    pub skipped_count: usize,
}

pub fn export_encrypted_db(vault: &UnlockedVault, dest_path: &Path) -> AppResult<()> {
    vault
        .conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;

    if let Some(parent) = dest_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }

    fs::copy(&vault.vault_path, dest_path)?;

    let mut src_salt_os = vault.vault_path.as_os_str().to_os_string();
    src_salt_os.push(".salt");
    let src_salt = Path::new(&src_salt_os);
    if src_salt.exists() {
        let mut dst_salt_os = dest_path.as_os_str().to_os_string();
        dst_salt_os.push(".salt");
        fs::copy(src_salt, Path::new(&dst_salt_os))?;
    }
    Ok(())
}

pub fn export_ambackup(
    vault: &UnlockedVault,
    dest_path: &Path,
    backup_password: &str,
) -> AppResult<()> {
    if backup_password.trim().len() < 4 {
        return Err(AppError::ValidationFailed(
            "备份密码至少需要 4 个字符。".to_string(),
        ));
    }

    ensure_ai_schema(&vault.conn)?;

    let mut cat_stmt = vault.conn.prepare(
        "SELECT name, icon, color, is_builtin, sort FROM categories ORDER BY sort ASC, id ASC",
    )?;
    let categories = cat_stmt
        .query_map([], |r| {
            Ok(BackupCategory {
                name: r.get(0)?,
                icon: r.get(1)?,
                color: r.get(2)?,
                is_builtin: r.get::<_, i64>(3)? != 0,
                sort: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut acc_stmt = vault.conn.prepare(
        "SELECT a.id, c.name, a.platform_name, a.url, a.username, a.password_enc,
                a.app_path, a.notes, a.tags, a.is_favorite, a.is_ai, a.ai_platform
         FROM accounts a
         INNER JOIN categories c ON c.id = a.category_id
         WHERE a.deleted_at IS NULL
         ORDER BY a.id ASC",
    )?;

    let mut accounts = Vec::new();
    let rows = acc_stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, i64>(9)? != 0,
            r.get::<_, i64>(10)? != 0,
            r.get::<_, Option<String>>(11)?,
        ))
    })?;

    for row in rows {
        let (
            acc_id,
            category_name,
            platform_name,
            url,
            username,
            pw_enc,
            app_path,
            notes,
            tags,
            is_favorite,
            is_ai,
            ai_platform,
        ) = row?;

        let plain_pw = decrypt_field(&vault.keys.field_key, &pw_enc)?;
        let (ai_api_key, ai_manual_note) = if is_ai {
            let cfg_row: Option<(Option<String>, Option<String>)> = vault
                .conn
                .query_row(
                    "SELECT credential_enc, extra FROM ai_sync_config WHERE account_id = ?1",
                    params![acc_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match cfg_row {
                Some((Some(cred_enc), note)) if !cred_enc.is_empty() => {
                    let dec_key = decrypt_field(&vault.keys.field_key, &cred_enc)?;
                    (Some((*dec_key).clone()), note)
                }
                Some((_, note)) => (None, note),
                None => (None, None),
            }
        } else {
            (None, None)
        };

        accounts.push(BackupAccount {
            category_name,
            platform_name,
            url,
            username,
            password: (*plain_pw).clone(),
            app_path,
            notes,
            tags,
            is_favorite,
            is_ai,
            ai_platform,
            ai_api_key,
            ai_manual_note,
        });
    }

    let payload = BackupPayload {
        exported_at: Utc::now().to_rfc3339(),
        categories,
        accounts,
    };

    let json_plain = Zeroizing::new(
        serde_json::to_string(&payload).map_err(|e| AppError::InternalError(e.to_string()))?,
    );

    let salt = generate_salt();
    let keys = derive_keys(backup_password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&keys.field_key)
        .map_err(|_| AppError::InternalError("cipher_init_failed".to_string()))?;

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, json_plain.as_bytes())
        .map_err(|_| AppError::InternalError("backup_encrypt_failed".to_string()))?;

    let envelope = BackupEnvelope {
        format: "ambackup-v1".to_string(),
        salt: hex::encode(salt),
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };

    if let Some(parent) = dest_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }

    let out_json = serde_json::to_string_pretty(&envelope)
        .map_err(|e| AppError::InternalError(e.to_string()))?;
    fs::write(dest_path, out_json)?;
    Ok(())
}

pub fn import_ambackup(
    vault: &UnlockedVault,
    src_path: &Path,
    backup_password: &str,
    overwrite_duplicates: bool,
) -> AppResult<ImportBackupResult> {
    if !src_path.is_file() {
        return Err(AppError::BackupCorrupt);
    }

    let raw = fs::read_to_string(src_path)?;
    let envelope: BackupEnvelope =
        serde_json::from_str(&raw).map_err(|_| AppError::BackupCorrupt)?;
    if envelope.format != "ambackup-v1" {
        return Err(AppError::BackupCorrupt);
    }

    let salt = parse_salt_hex(&envelope.salt).map_err(|_| AppError::BackupCorrupt)?;
    let nonce_bytes = BASE64
        .decode(&envelope.nonce)
        .map_err(|_| AppError::BackupCorrupt)?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext)
        .map_err(|_| AppError::BackupCorrupt)?;

    if nonce_bytes.len() != 12 {
        return Err(AppError::BackupCorrupt);
    }

    let keys = derive_keys(backup_password, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&keys.field_key)
        .map_err(|_| AppError::InternalError("cipher_init_failed".to_string()))?;
    let plain_bytes = Zeroizing::new(
        cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
            .map_err(|_| AppError::BackupBadPassword)?,
    );

    let payload: BackupPayload =
        serde_json::from_slice(&plain_bytes).map_err(|_| AppError::BackupCorrupt)?;

    ensure_ai_schema(&vault.conn)?;

    let now = Utc::now().to_rfc3339();
    for cat in &payload.categories {
        let exists: Option<i64> = vault
            .conn
            .query_row(
                "SELECT id FROM categories WHERE name = ?1 LIMIT 1",
                params![cat.name],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            vault.conn.execute(
                "INSERT INTO categories (name, icon, color, is_builtin, sort, created_at)
                 VALUES (?1, ?2, ?3, 0, ?4, ?5)",
                params![cat.name, cat.icon, cat.color, cat.sort, now],
            )?;
        }
    }

    let mut imported_count = 0usize;
    let mut updated_count = 0usize;
    let mut skipped_count = 0usize;

    for acc in &payload.accounts {
        let cat_id: i64 = vault
            .conn
            .query_row(
                "SELECT id FROM categories WHERE name = ?1 LIMIT 1",
                params![acc.category_name],
                |r| r.get(0),
            )
            .optional()?
            .or_else(|| {
                vault
                    .conn
                    .query_row("SELECT id FROM categories WHERE name = '其他' LIMIT 1", [], |r| r.get(0))
                    .ok()
            })
            .ok_or_else(|| AppError::DatabaseError("missing_fallback_category".to_string()))?;

        let existing_id: Option<i64> = vault
            .conn
            .query_row(
                "SELECT id FROM accounts WHERE platform_name = ?1 AND username = ?2 AND deleted_at IS NULL LIMIT 1",
                params![acc.platform_name, acc.username],
                |r| r.get(0),
            )
            .optional()?;

        let pw_enc = encrypt_field(&vault.keys.field_key, &acc.password)?;

        let target_acc_id = match existing_id {
            Some(_eid) if !overwrite_duplicates => {
                skipped_count += 1;
                continue;
            }
            Some(eid) => {
                vault.conn.execute(
                    "UPDATE accounts
                     SET category_id = ?1, url = ?2, password_enc = ?3, app_path = ?4,
                         notes = ?5, tags = ?6, is_favorite = ?7, is_ai = ?8,
                         ai_platform = ?9, updated_at = ?10
                     WHERE id = ?11",
                    params![
                        cat_id,
                        acc.url,
                        pw_enc,
                        acc.app_path,
                        acc.notes,
                        acc.tags,
                        if acc.is_favorite { 1 } else { 0 },
                        if acc.is_ai { 1 } else { 0 },
                        acc.ai_platform,
                        now,
                        eid
                    ],
                )?;
                updated_count += 1;
                eid
            }
            None => {
                vault.conn.execute(
                    "INSERT INTO accounts (
                        category_id, platform_name, url, username, password_enc,
                        app_path, notes, tags, is_favorite, is_ai, ai_platform,
                        created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
                    params![
                        cat_id,
                        acc.platform_name,
                        acc.url,
                        acc.username,
                        pw_enc,
                        acc.app_path,
                        acc.notes,
                        acc.tags,
                        if acc.is_favorite { 1 } else { 0 },
                        if acc.is_ai { 1 } else { 0 },
                        acc.ai_platform,
                        now
                    ],
                )?;
                imported_count += 1;
                vault.conn.last_insert_rowid()
            }
        };

        if acc.is_ai && (acc.ai_api_key.is_some() || acc.ai_manual_note.is_some()) {
            let _ = save_ai_config(
                vault,
                SaveAiConfigInput {
                    account_id: target_acc_id,
                    enabled: true,
                    api_key: acc.ai_api_key.clone(),
                    manual_note: acc.ai_manual_note.clone(),
                },
            )?;
            let _ = get_ai_config(&vault.conn, target_acc_id)?;
        }
    }

    Ok(ImportBackupResult {
        imported_count,
        updated_count,
        skipped_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{list_accounts, reveal_account_password, save_account, AccountListQuery, SaveAccountInput};
    use crate::category::list_categories;
    use crate::crypto::{compute_verifier, derive_keys, generate_salt};
    use crate::db::{init_schema, open_encrypted_db};

    fn setup_vault_in(dir: &Path) -> UnlockedVault {
        let db_path = dir.join("vault.db");
        let salt = generate_salt();
        let keys = derive_keys("MasterPass#2026", &salt).expect("derive");
        let verifier = compute_verifier(&keys.db_key).expect("verifier");
        let conn = open_encrypted_db(&db_path, &keys.db_key).expect("open");
        init_schema(&conn, &hex::encode(salt), &verifier).expect("init");
        UnlockedVault {
            conn,
            keys,
            vault_path: db_path,
        }
    }

    #[test]
    fn test_security_audit_no_plaintext_leak_on_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault = setup_vault_in(dir.path());
        let cats = list_categories(&vault.conn).expect("cats");
        let ai_cat = cats.iter().find(|c| c.name == "AI").expect("AI");

        let secret_pw = "AuditSecret#Pass!2026";
        let secret_api_key = "sk-audit-secret-key-9988";

        let saved = save_account(
            &vault,
            SaveAccountInput {
                id: None,
                category_id: ai_cat.id,
                platform_name: "DeepSeek".to_string(),
                url: Some("https://platform.deepseek.com".to_string()),
                username: "audit@example.com".to_string(),
                password: Some(secret_pw.to_string()),
                app_path: None,
                notes: None,
                tags: None,
                is_favorite: true,
                is_ai: true,
                ai_platform: Some("deepseek".to_string()),
            },
        )
        .expect("save account");

        save_ai_config(
            &vault,
            SaveAiConfigInput {
                account_id: saved.account.id,
                enabled: true,
                api_key: Some(secret_api_key.to_string()),
                manual_note: Some("Plan Note".to_string()),
            },
        )
        .expect("save ai config");

        let ambackup_path = dir.path().join("export.ambackup");
        export_ambackup(&vault, &ambackup_path, "BackupPass#2026").expect("export");

        vault
            .conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .expect("checkpoint");

        // 全量扫描 vault.db 与 export.ambackup，确认绝无明文密码或 API Key 泄露
        for path in [&vault.vault_path, &ambackup_path] {
            let bytes = fs::read(path).expect("read bytes");
            assert!(
                !bytes.windows(secret_pw.len()).any(|w| w == secret_pw.as_bytes()),
                "Plaintext password leaked in {:?}",
                path
            );
            assert!(
                !bytes
                    .windows(secret_api_key.len())
                    .any(|w| w == secret_api_key.as_bytes()),
                "Plaintext API key leaked in {:?}",
                path
            );
        }
    }

    #[test]
    fn test_ambackup_export_import_skip_overwrite_and_bad_password() {
        let dir1 = tempfile::tempdir().expect("dir1");
        let dir2 = tempfile::tempdir().expect("dir2");
        let v1 = setup_vault_in(dir1.path());
        let cats = list_categories(&v1.conn).expect("cats");

        save_account(
            &v1,
            SaveAccountInput {
                id: None,
                category_id: cats[0].id,
                platform_name: "GitHub".to_string(),
                url: Some("https://github.com".to_string()),
                username: "octocat".to_string(),
                password: Some("NewSecret!123".to_string()),
                app_path: None,
                notes: Some("from v1".to_string()),
                tags: None,
                is_favorite: false,
                is_ai: false,
                ai_platform: None,
            },
        )
        .expect("save v1");

        let backup_file = dir1.path().join("test.ambackup");
        export_ambackup(&v1, &backup_file, "BakPass!99").expect("export");

        let v2 = setup_vault_in(dir2.path());
        // 错误密码必须拦截
        let bad = import_ambackup(&v2, &backup_file, "WrongPass", false);
        assert!(matches!(bad, Err(AppError::BackupBadPassword)));

        // 首次导入
        let r1 = import_ambackup(&v2, &backup_file, "BakPass!99", false).expect("import 1");
        assert_eq!(r1.imported_count, 1);
        assert_eq!(r1.skipped_count, 0);

        // 重复导入选择跳过
        let r2 = import_ambackup(&v2, &backup_file, "BakPass!99", false).expect("import skip");
        assert_eq!(r2.skipped_count, 1);
        assert_eq!(r2.updated_count, 0);

        // 重复导入选择覆盖
        let r3 = import_ambackup(&v2, &backup_file, "BakPass!99", true).expect("import overwrite");
        assert_eq!(r3.updated_count, 1);

        let list2 = list_accounts(&v2.conn, AccountListQuery::default()).expect("list2");
        assert_eq!(list2.len(), 1);
        let pw2 = reveal_account_password(&v2, list2[0].id).expect("reveal2");
        assert_eq!(pw2, "NewSecret!123");
    }
}

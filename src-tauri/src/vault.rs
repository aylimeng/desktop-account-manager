use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use directories::BaseDirs;
use rusqlite::{params, Connection};
use serde::Serialize;
use zeroize::Zeroizing;

use crate::crypto::{
    compute_verifier, decrypt_field, derive_keys, encrypt_field, generate_salt, parse_salt_hex,
    verify_verifier, DerivedKeys,
};
use crate::db::{
    init_schema, open_encrypted_db, read_meta, rekey_database, verify_db_readable, write_meta,
    META_KEY_SALT, META_KEY_VERIFIER,
};
use crate::error::{AppError, AppResult};

const MIN_MASTER_PASSWORD_LEN: usize = 8;

/// 返回给前端的保险箱状态（绝不包含任何密钥或敏感数据）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub vault_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derive_elapsed_ms: Option<u64>,
}

/// 已解锁态的内部上下文（Drop 时自动关闭 DB 连接并 zeroize 密钥）
pub struct UnlockedVault {
    pub conn: Connection,
    pub keys: DerivedKeys,
    pub vault_path: PathBuf,
}

enum VaultState {
    Locked { vault_path: PathBuf },
    Unlocked(UnlockedVault),
}

pub struct VaultManager {
    state: Mutex<VaultState>,
}

impl VaultManager {
    pub fn new() -> AppResult<Self> {
        let default_path = Self::default_vault_path()?;
        Ok(Self {
            state: Mutex::new(VaultState::Locked {
                vault_path: default_path,
            }),
        })
    }

    /// 默认数据目录：%APPDATA%/AccountManager/vault.db
    pub fn default_data_dir() -> AppResult<PathBuf> {
        let base_dirs = BaseDirs::new()
            .ok_or_else(|| AppError::InternalError("cannot_resolve_appdata".to_string()))?;
        let dir = base_dirs.data_dir().join("AccountManager");
        if !dir.exists() {
            fs::create_dir_all(&dir)?;
        }
        Ok(dir)
    }

    pub fn default_vault_path() -> AppResult<PathBuf> {
        Ok(Self::default_data_dir()?.join("vault.db"))
    }

    fn salt_path_for(vault_path: &Path) -> PathBuf {
        let mut os = vault_path.as_os_str().to_os_string();
        os.push(".salt");
        PathBuf::from(os)
    }

    pub fn status(&self) -> AppResult<VaultStatus> {
        let guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        match &*guard {
            VaultState::Locked { vault_path } => Ok(VaultStatus {
                initialized: vault_path.exists() && Self::salt_path_for(vault_path).exists(),
                unlocked: false,
                vault_path: vault_path.to_string_lossy().to_string(),
                derive_elapsed_ms: None,
            }),
            VaultState::Unlocked(v) => Ok(VaultStatus {
                initialized: true,
                unlocked: true,
                vault_path: v.vault_path.to_string_lossy().to_string(),
                derive_elapsed_ms: None,
            }),
        }
    }

    pub fn create_vault(
        &self,
        master_password: String,
        custom_path: Option<String>,
    ) -> AppResult<VaultStatus> {
        let master_password = Zeroizing::new(master_password);
        Self::validate_password_policy(&master_password)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        let target_path = match custom_path {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => Self::default_vault_path()?,
        };

        if target_path.exists() {
            return Err(AppError::VaultAlreadyExists);
        }

        if let Some(parent) = target_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)?;
            }
        }

        let salt = generate_salt();
        let salt_hex = hex::encode(salt);

        let start = Instant::now();
        let keys = derive_keys(&master_password, &salt)?;
        let elapsed_ms = start.elapsed().as_millis() as u64;

        let verifier_hex = compute_verifier(&keys.verifier_key)?;

        let conn = open_encrypted_db(&target_path, &keys.db_key)?;
        if let Err(err) = init_schema(&conn, &salt_hex, &verifier_hex) {
            drop(conn);
            let _ = fs::remove_file(&target_path);
            return Err(err);
        }

        let salt_path = Self::salt_path_for(&target_path);
        if let Err(err) = fs::write(&salt_path, &salt_hex) {
            drop(conn);
            let _ = fs::remove_file(&target_path);
            return Err(AppError::from(err));
        }

        tracing::info!(
            action = "vault_create",
            derive_ms = elapsed_ms,
            "Vault created and unlocked"
        );

        let vault_path_str = target_path.to_string_lossy().to_string();
        *guard = VaultState::Unlocked(UnlockedVault {
            conn,
            keys,
            vault_path: target_path,
        });

        Ok(VaultStatus {
            initialized: true,
            unlocked: true,
            vault_path: vault_path_str,
            derive_elapsed_ms: Some(elapsed_ms),
        })
    }

    pub fn unlock_vault(
        &self,
        master_password: String,
        custom_path: Option<String>,
    ) -> AppResult<VaultStatus> {
        let master_password = Zeroizing::new(master_password);
        if master_password.is_empty() {
            return Err(AppError::VaultWrongPassword);
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        let target_path = match custom_path {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => match &*guard {
                VaultState::Locked { vault_path } => vault_path.clone(),
                VaultState::Unlocked(v) => v.vault_path.clone(),
            },
        };

        let salt_path = Self::salt_path_for(&target_path);
        if !target_path.exists() || !salt_path.exists() {
            return Err(AppError::VaultNotFound);
        }

        let salt_hex = fs::read_to_string(&salt_path)?;
        let salt = parse_salt_hex(&salt_hex).map_err(|_| AppError::VaultWrongPassword)?;

        let start = Instant::now();
        let keys = derive_keys(&master_password, &salt)?;
        let elapsed_ms = start.elapsed().as_millis() as u64;

        let conn = open_encrypted_db(&target_path, &keys.db_key)?;
        verify_db_readable(&conn)?;

        let stored_verifier = read_meta(&conn, META_KEY_VERIFIER)?
            .ok_or(AppError::VaultWrongPassword)?;

        if !verify_verifier(&keys.verifier_key, &stored_verifier) {
            tracing::warn!(action = "vault_unlock", result = "wrong_password");
            return Err(AppError::VaultWrongPassword);
        }

        tracing::info!(
            action = "vault_unlock",
            derive_ms = elapsed_ms,
            result = "ok"
        );

        let vault_path_str = target_path.to_string_lossy().to_string();
        *guard = VaultState::Unlocked(UnlockedVault {
            conn,
            keys,
            vault_path: target_path,
        });

        Ok(VaultStatus {
            initialized: true,
            unlocked: true,
            vault_path: vault_path_str,
            derive_elapsed_ms: Some(elapsed_ms),
        })
    }

    pub fn lock_vault(&self) -> AppResult<VaultStatus> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        let vault_path = match &*guard {
            VaultState::Locked { vault_path } => vault_path.clone(),
            VaultState::Unlocked(v) => v.vault_path.clone(),
        };

        *guard = VaultState::Locked {
            vault_path: vault_path.clone(),
        };

        tracing::info!(action = "vault_lock", result = "ok");

        Ok(VaultStatus {
            initialized: vault_path.exists() && Self::salt_path_for(&vault_path).exists(),
            unlocked: false,
            vault_path: vault_path.to_string_lossy().to_string(),
            derive_elapsed_ms: None,
        })
    }

    pub fn change_master_password(
        &self,
        old_password: String,
        new_password: String,
    ) -> AppResult<()> {
        let old_password = Zeroizing::new(old_password);
        let new_password = Zeroizing::new(new_password);
        Self::validate_password_policy(&new_password)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        let unlocked = match &mut *guard {
            VaultState::Unlocked(v) => v,
            VaultState::Locked { .. } => return Err(AppError::VaultLocked),
        };

        let old_salt_hex = read_meta(&unlocked.conn, META_KEY_SALT)?
            .ok_or(AppError::DataDecryptFailed)?;
        let old_salt = parse_salt_hex(&old_salt_hex)?;
        let old_keys_check = derive_keys(&old_password, &old_salt)?;

        let stored_verifier = read_meta(&unlocked.conn, META_KEY_VERIFIER)?
            .ok_or(AppError::DataDecryptFailed)?;
        if !verify_verifier(&old_keys_check.verifier_key, &stored_verifier) {
            return Err(AppError::VaultWrongPassword);
        }

        let new_salt = generate_salt();
        let new_salt_hex = hex::encode(new_salt);
        let new_keys = derive_keys(&new_password, &new_salt)?;
        let new_verifier_hex = compute_verifier(&new_keys.verifier_key)?;

        let tx = unlocked.conn.transaction()?;

        {
            let mut stmt = tx.prepare("SELECT id, password_enc FROM accounts")?;
            let account_rows: Vec<(i64, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;

            for (id, enc) in account_rows {
                let plain = decrypt_field(&unlocked.keys.field_key, &enc)?;
                let re_enc = encrypt_field(&new_keys.field_key, &plain)?;
                tx.execute(
                    "UPDATE accounts SET password_enc = ?1 WHERE id = ?2",
                    params![re_enc, id],
                )?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "SELECT account_id, credential_enc FROM ai_sync_config WHERE credential_enc IS NOT NULL",
            )?;
            let cred_rows: Vec<(i64, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;

            for (account_id, enc) in cred_rows {
                let plain = decrypt_field(&unlocked.keys.field_key, &enc)?;
                let re_enc = encrypt_field(&new_keys.field_key, &plain)?;
                tx.execute(
                    "UPDATE ai_sync_config SET credential_enc = ?1 WHERE account_id = ?2",
                    params![re_enc, account_id],
                )?;
            }
        }

        write_meta(&tx, META_KEY_SALT, &new_salt_hex)?;
        write_meta(&tx, META_KEY_VERIFIER, &new_verifier_hex)?;
        tx.commit()?;

        rekey_database(&unlocked.conn, &new_keys.db_key)?;

        let salt_path = Self::salt_path_for(&unlocked.vault_path);
        fs::write(&salt_path, &new_salt_hex)?;
        unlocked.keys = new_keys;

        tracing::info!(action = "vault_change_password", result = "ok");
        Ok(())
    }

    pub fn with_unlocked<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&UnlockedVault) -> AppResult<T>,
    {
        let guard = self
            .state
            .lock()
            .map_err(|_| AppError::InternalError("vault_mutex_poisoned".to_string()))?;

        match &*guard {
            VaultState::Unlocked(v) => f(v),
            VaultState::Locked { .. } => Err(AppError::VaultLocked),
        }
    }

    fn validate_password_policy(password: &str) -> AppResult<()> {
        if password.chars().count() < MIN_MASTER_PASSWORD_LEN {
            return Err(AppError::ValidationFailed(format!(
                "主密码长度至少需要 {} 位。",
                MIN_MASTER_PASSWORD_LEN
            )));
        }
        Ok(())
    }
}

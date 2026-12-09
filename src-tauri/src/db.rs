use std::path::Path;

use chrono::Utc;
use rusqlite::{params, Connection};

use crate::crypto::KEY_LEN;
use crate::error::{AppError, AppResult};

pub const CURRENT_VAULT_VERSION: &str = "1";
pub const META_KEY_VAULT_VERSION: &str = "vault_version";
pub const META_KEY_SALT: &str = "kdf_salt";
pub const META_KEY_VERIFIER: &str = "unlock_verifier";

/// 内置分类清单（文档第 4.2 章）：名称、图标标识、预设颜色、排序
const BUILTIN_CATEGORIES: &[(&str, &str, &str, i64)] = &[
    ("AI", "sparkles", "#6366F1", 1),
    ("社交", "chatbubbles", "#EC4899", 2),
    ("邮箱", "mail", "#3B82F6", 3),
    ("开发工具", "code-slash", "#10B981", 4),
    ("金融", "card", "#F59E0B", 5),
    ("购物", "cart", "#EF4444", 6),
    ("娱乐", "film", "#8B5CF6", 7),
    ("游戏", "game-controller", "#14B8A6", 8),
    ("工作", "briefcase", "#0EA5E9", 9),
    ("其他", "ellipsis-horizontal", "#64748B", 10),
];

/// 打开 SQLCipher 加密数据库并注入 256-bit 原始 Hex 密钥
pub fn open_encrypted_db(path: &Path, db_key: &[u8; KEY_LEN]) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    let key_hex = zeroize::Zeroizing::new(hex::encode(db_key));

    let pragma_sql = zeroize::Zeroizing::new(format!("PRAGMA key = \"x'{}'\";", *key_hex));
    conn.execute_batch(&pragma_sql)?;

    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;

    Ok(conn)
}

/// 校验数据库是否可正常解密读取（主密码错误时在此快速失败）
pub fn verify_db_readable(conn: &Connection) -> AppResult<()> {
    conn.query_row("SELECT count(*) FROM sqlite_master;", [], |row| {
        row.get::<_, i64>(0)
    })
    .map(|_| ())
    .map_err(|_| AppError::VaultWrongPassword)
}

/// 初始化第 9 章 5 张核心表、索引、内置分类及 app_meta 元数据
pub fn init_schema(conn: &Connection, salt_hex: &str, verifier_hex: &str) -> AppResult<()> {
    conn.execute_batch(
        "BEGIN IMMEDIATE;

        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            icon TEXT,
            color TEXT,
            is_builtin INTEGER NOT NULL DEFAULT 0,
            sort INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY,
            category_id INTEGER NOT NULL REFERENCES categories(id),
            platform_name TEXT NOT NULL,
            url TEXT,
            username TEXT NOT NULL,
            password_enc TEXT NOT NULL,
            app_path TEXT,
            notes TEXT,
            tags TEXT,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            is_ai INTEGER NOT NULL DEFAULT 0,
            ai_platform TEXT,
            last_login_at TEXT,
            deleted_at TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ai_usage (
            id INTEGER PRIMARY KEY,
            account_id INTEGER NOT NULL REFERENCES accounts(id),
            tokens_used INTEGER,
            tokens_total INTEGER,
            balance_remaining REAL,
            requests INTEGER,
            cost REAL,
            currency TEXT,
            period_start TEXT,
            period_end TEXT,
            source TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS ai_sync_config (
            account_id INTEGER PRIMARY KEY REFERENCES accounts(id),
            enabled INTEGER NOT NULL DEFAULT 0,
            credential_enc TEXT,
            extra TEXT,
            last_sync_at TEXT,
            last_sync_status TEXT,
            last_sync_error TEXT
        );

        CREATE TABLE IF NOT EXISTS app_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_accounts_category_id ON accounts(category_id);
        CREATE INDEX IF NOT EXISTS idx_accounts_platform_name ON accounts(platform_name);
        CREATE INDEX IF NOT EXISTS idx_ai_usage_account_created ON ai_usage(account_id, created_at DESC);

        COMMIT;",
    )?;

    let now = Utc::now().to_rfc3339();
    for (name, icon, color, sort) in BUILTIN_CATEGORIES {
        conn.execute(
            "INSERT OR IGNORE INTO categories (name, icon, color, is_builtin, sort, created_at)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)",
            params![name, icon, color, sort, now],
        )?;
    }

    write_meta(conn, META_KEY_VAULT_VERSION, CURRENT_VAULT_VERSION)?;
    write_meta(conn, META_KEY_SALT, salt_hex)?;
    write_meta(conn, META_KEY_VERIFIER, verifier_hex)?;

    Ok(())
}

pub fn read_meta(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT value FROM app_meta WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    if let Some(row) = rows.next()? {
        Ok(Some(row.get::<_, String>(0)?))
    } else {
        Ok(None)
    }
}

pub fn write_meta(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// 使用 SQLCipher PRAGMA rekey 更换整库加密密钥
pub fn rekey_database(conn: &Connection, new_db_key: &[u8; KEY_LEN]) -> AppResult<()> {
    let key_hex = zeroize::Zeroizing::new(hex::encode(new_db_key));
    let pragma_sql = zeroize::Zeroizing::new(format!("PRAGMA rekey = \"x'{}'\";", *key_hex));
    conn.execute_batch(&pragma_sql)?;
    Ok(())
}

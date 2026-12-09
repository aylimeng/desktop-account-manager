use std::path::Path;
use std::process::Command;

use chrono::Utc;
use rusqlite::{params, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::vault::UnlockedVault;

/// 严格校验网址协议：仅允许 http:// 和 https://
pub fn validate_http_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::UrlInvalid);
    }

    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(AppError::UrlInvalid);
    }

    let after_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    let host = after_scheme.split('/').next().unwrap_or("");
    let host_no_port = host.split(':').next().unwrap_or("");
    if host_no_port.is_empty() || (!host_no_port.contains('.') && host_no_port != "localhost") {
        return Err(AppError::UrlInvalid);
    }

    Ok(trimmed.to_string())
}

fn update_last_login_at(vault: &UnlockedVault, id: i64) -> AppResult<String> {
    let now = Utc::now().to_rfc3339();
    vault.conn.execute(
        "UPDATE accounts SET last_login_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    Ok(now)
}

fn spawn_browser(url: &str) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
        return Ok(());
    }
}

pub fn open_account_url(vault: &UnlockedVault, id: i64) -> AppResult<String> {
    let url_opt: Option<String> = vault
        .conn
        .query_row(
            "SELECT url FROM accounts WHERE id = ?1 AND deleted_at IS NULL",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();

    let raw_url = url_opt
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::ValidationFailed("该账号未配置网址。".to_string()))?;

    let valid_url = validate_http_url(&raw_url)?;
    spawn_browser(&valid_url)?;
    update_last_login_at(vault, id)
}

pub fn launch_account_app(vault: &UnlockedVault, id: i64) -> AppResult<String> {
    let app_path_opt: Option<String> = vault
        .conn
        .query_row(
            "SELECT app_path FROM accounts WHERE id = ?1 AND deleted_at IS NULL",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();

    let app_path = app_path_opt
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::ValidationFailed("该账号未配置桌面程序路径。".to_string()))?;

    let path = Path::new(&app_path);
    if !path.is_file() {
        return Err(AppError::AppPathNotFound(app_path));
    }

    #[cfg(target_os = "windows")]
    {
        let is_shortcut = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false);
        if is_shortcut {
            Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
        } else {
            Command::new(path)
                .spawn()
                .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        Command::new(path)
            .spawn()
            .map_err(|e| AppError::AppLaunchFailed(e.to_string()))?;
    }

    update_last_login_at(vault, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_http_url_blocks_dangerous_schemes() {
        assert!(validate_http_url("https://platform.openai.com/login").is_ok());
        assert!(validate_http_url("http://localhost:8080").is_ok());

        assert!(matches!(
            validate_http_url("file:///C:/Windows/System32/calc.exe"),
            Err(AppError::UrlInvalid)
        ));
        assert!(matches!(
            validate_http_url("javascript:alert(1)"),
            Err(AppError::UrlInvalid)
        ));
        assert!(matches!(
            validate_http_url("custom-scheme://open?cmd=1"),
            Err(AppError::UrlInvalid)
        ));
        assert!(matches!(
            validate_http_url("https://evil.com & calc.exe"),
            Err(AppError::UrlInvalid)
        ));
    }
}

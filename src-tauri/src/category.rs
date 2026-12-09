use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const MAX_CATEGORY_NAME_LEN: usize = 20;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryItem {
    pub id: i64,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub is_builtin: bool,
    pub sort: i64,
    pub account_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCategoryInput {
    pub id: Option<i64>,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteCategoryInput {
    pub id: i64,
    pub target_category_id: Option<i64>,
}

pub fn list_categories(conn: &Connection) -> AppResult<Vec<CategoryItem>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.icon, c.color, c.is_builtin, c.sort, c.created_at,
                COUNT(a.id) AS account_count
         FROM categories c
         LEFT JOIN accounts a ON a.category_id = c.id AND a.deleted_at IS NULL
         GROUP BY c.id
         ORDER BY c.sort ASC, c.id ASC",
    )?;

    let rows = stmt.query_map([], |row| {
        Ok(CategoryItem {
            id: row.get(0)?,
            name: row.get(1)?,
            icon: row.get(2)?,
            color: row.get(3)?,
            is_builtin: row.get::<_, i64>(4)? != 0,
            sort: row.get(5)?,
            created_at: row.get(6)?,
            account_count: row.get(7)?,
        })
    })?;

    let mut items = Vec::new();
    for item in rows {
        items.push(item?);
    }
    Ok(items)
}

pub fn save_category(conn: &Connection, input: SaveCategoryInput) -> AppResult<CategoryItem> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::ValidationFailed("分类名称不能为空。".to_string()));
    }
    if name.chars().count() > MAX_CATEGORY_NAME_LEN {
        return Err(AppError::ValidationFailed(format!(
            "分类名称不能超过 {} 个字符。",
            MAX_CATEGORY_NAME_LEN
        )));
    }

    let exclude_id = input.id.unwrap_or(-1);
    let dup: Option<i64> = conn
        .query_row(
            "SELECT id FROM categories WHERE name = ?1 AND id != ?2 LIMIT 1",
            params![name, exclude_id],
            |row| row.get(0),
        )
        .optional()?;

    if dup.is_some() {
        return Err(AppError::ValidationFailed("分类名称已存在，请勿重复。".to_string()));
    }

    let icon = input.icon.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });
    let color = input.color.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    });

    let target_id = if let Some(id) = input.id {
        let exists: Option<i64> = conn
            .query_row("SELECT id FROM categories WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::ValidationFailed("要编辑的分类不存在。".to_string()));
        }

        if let Some(sort) = input.sort {
            conn.execute(
                "UPDATE categories SET name = ?1, icon = ?2, color = ?3, sort = ?4 WHERE id = ?5",
                params![name, icon, color, sort, id],
            )?;
        } else {
            conn.execute(
                "UPDATE categories SET name = ?1, icon = ?2, color = ?3 WHERE id = ?4",
                params![name, icon, color, id],
            )?;
        }
        id
    } else {
        let next_sort = match input.sort {
            Some(s) => s,
            None => {
                let max_sort: i64 = conn.query_row(
                    "SELECT COALESCE(MAX(sort), 0) FROM categories",
                    [],
                    |r| r.get(0),
                )?;
                max_sort + 1
            }
        };
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO categories (name, icon, color, is_builtin, sort, created_at)
             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            params![name, icon, color, next_sort, now],
        )?;
        conn.last_insert_rowid()
    };

    list_categories(conn)?
        .into_iter()
        .find(|c| c.id == target_id)
        .ok_or_else(|| AppError::InternalError("category_not_found_after_save".to_string()))
}

pub fn delete_category(conn: &Connection, input: DeleteCategoryInput) -> AppResult<()> {
    let is_builtin: Option<i64> = conn
        .query_row(
            "SELECT is_builtin FROM categories WHERE id = ?1",
            params![input.id],
            |row| row.get(0),
        )
        .optional()?;

    let Some(builtin_flag) = is_builtin else {
        return Err(AppError::ValidationFailed("分类不存在。".to_string()));
    };

    if builtin_flag != 0 {
        return Err(AppError::ValidationFailed("内置分类禁止删除。".to_string()));
    }

    let account_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM accounts WHERE category_id = ?1",
        params![input.id],
        |row| row.get(0),
    )?;

    if account_count > 0 {
        let target_id = match input.target_category_id {
            Some(tid) => tid,
            None => conn
                .query_row(
                    "SELECT id FROM categories WHERE name = '其他' LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or_else(|| {
                    AppError::ValidationFailed("未找到默认迁移分类「其他」。".to_string())
                })?,
        };

        if target_id == input.id {
            return Err(AppError::ValidationFailed(
                "目标迁移分类不能与待删除分类相同。".to_string(),
            ));
        }

        let target_exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM categories WHERE id = ?1",
                params![target_id],
                |row| row.get(0),
            )
            .optional()?;
        if target_exists.is_none() {
            return Err(AppError::ValidationFailed("目标迁移分类不存在。".to_string()));
        }

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE accounts SET category_id = ?1, updated_at = ?2 WHERE category_id = ?3",
            params![target_id, now, input.id],
        )?;
    }

    conn.execute("DELETE FROM categories WHERE id = ?1", params![input.id])?;
    Ok(())
}

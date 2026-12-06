//! The `categories` table.

use bookmarks_core::Category;
use bookmarks_tools::CategoryCount;
use serde::Deserialize;

use super::decode;
use crate::host::{Host, HostError, SqlValue};

const COLUMNS: &str = "id, name, slug, seeded, created_at";

#[derive(Debug, Deserialize)]
struct CategoryRow {
    id: i64,
    name: String,
    slug: String,
    seeded: i64,
    created_at: String,
    #[serde(default)]
    count: Option<u64>,
}

impl CategoryRow {
    fn category(self) -> (Category, u64) {
        let count = self.count.unwrap_or(0);
        let category = Category {
            id: self.id,
            name: self.name,
            slug: self.slug,
            seeded: self.seeded != 0,
            created_at: self.created_at,
        };
        (category, count)
    }
}

async fn select(
    host: &dyn Host,
    sql: &str,
    params: &[SqlValue],
) -> Result<Vec<(Category, u64)>, HostError> {
    host.query(sql, params)
        .await?
        .into_iter()
        .map(|row| decode::<CategoryRow>(row).map(CategoryRow::category))
        .collect()
}

/// Every category, by name (binary order, as the old Postgres on Alpine/musl).
///
/// # Errors
/// [`HostError::Storage`].
pub async fn list(host: &dyn Host) -> Result<Vec<Category>, HostError> {
    let sql = format!("SELECT {COLUMNS} FROM categories ORDER BY name, id");
    Ok(select(host, &sql, &[])
        .await?
        .into_iter()
        .map(|(c, _)| c)
        .collect())
}

/// Every category with its number of bookmarks, by name.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn list_with_counts(host: &dyn Host) -> Result<Vec<CategoryCount>, HostError> {
    let sql = format!(
        "SELECT {COLUMNS}, (SELECT count(*) FROM resources r WHERE r.category_id = categories.id) \
         AS count FROM categories ORDER BY name, id"
    );
    Ok(select(host, &sql, &[])
        .await?
        .into_iter()
        .map(|(category, count)| CategoryCount { category, count })
        .collect())
}

/// The category with this slug.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn by_slug(host: &dyn Host, slug: &str) -> Result<Option<Category>, HostError> {
    let sql = format!("SELECT {COLUMNS} FROM categories WHERE slug = ?1");
    Ok(select(host, &sql, &[slug.into()])
        .await?
        .into_iter()
        .next()
        .map(|(c, _)| c))
}

/// The category with this id.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn by_id(host: &dyn Host, id: i64) -> Result<Option<Category>, HostError> {
    let sql = format!("SELECT {COLUMNS} FROM categories WHERE id = ?1");
    Ok(select(host, &sql, &[SqlValue::Integer(id)])
        .await?
        .into_iter()
        .next()
        .map(|(c, _)| c))
}

/// A category other than `except_id` that already uses `name` or `slug`.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn clash(
    host: &dyn Host,
    name: &str,
    slug: &str,
    except_id: Option<i64>,
) -> Result<Option<Category>, HostError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM categories WHERE (name = ?1 OR slug = ?2) AND id != ?3 LIMIT 1"
    );
    let params = [
        name.into(),
        slug.into(),
        SqlValue::Integer(except_id.unwrap_or(0)),
    ];
    Ok(select(host, &sql, &params)
        .await?
        .into_iter()
        .next()
        .map(|(c, _)| c))
}

/// Insert a category (not seeded); returns it.
///
/// # Errors
/// [`HostError::Constraint`] when the name or slug exists.
pub async fn insert(
    host: &dyn Host,
    name: &str,
    slug: &str,
    created_at: &str,
) -> Result<Category, HostError> {
    let sql = format!(
        "INSERT INTO categories (name, slug, seeded, created_at) VALUES (?1, ?2, 0, ?3) \
         RETURNING {COLUMNS}"
    );
    let params = [name.into(), slug.into(), created_at.into()];
    select(host, &sql, &params)
        .await?
        .into_iter()
        .next()
        .map(|(c, _)| c)
        .ok_or(HostError::Storage)
}

/// Rename category `id`; `None` when it does not exist.
///
/// # Errors
/// [`HostError::Constraint`] when the name or slug exists.
pub async fn update(
    host: &dyn Host,
    id: i64,
    name: &str,
    slug: &str,
) -> Result<Option<Category>, HostError> {
    let sql =
        format!("UPDATE categories SET name = ?1, slug = ?2 WHERE id = ?3 RETURNING {COLUMNS}");
    let params = [name.into(), slug.into(), SqlValue::Integer(id)];
    Ok(select(host, &sql, &params)
        .await?
        .into_iter()
        .next()
        .map(|(c, _)| c))
}

//! The `resources` table (saved links).

use bookmarks_core::{Bookmark, CategoryRef, search_fold};
use serde::Deserialize;

use super::decode;
use crate::host::{Host, HostError, SqlValue};

const SELECT: &str = "SELECT r.id, r.url, r.title, r.description, r.type, r.tags, r.slug, \
    r.created_at, c.id AS category_id, c.name AS category_name, c.slug AS category_slug \
    FROM resources r JOIN categories c ON c.id = r.category_id";

/// A `resources` row joined with its category.
#[derive(Debug, Deserialize)]
struct BookmarkRow {
    id: i64,
    url: String,
    title: String,
    description: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    tags: String,
    slug: String,
    created_at: String,
    category_id: i64,
    category_name: String,
    category_slug: String,
}

impl BookmarkRow {
    fn into_bookmark(self) -> Result<Bookmark, HostError> {
        let tags: Vec<String> = serde_json::from_str(&self.tags).map_err(|_| HostError::Storage)?;
        Ok(Bookmark {
            id: self.id,
            url: self.url,
            title: self.title,
            description: self.description,
            kind: self.kind,
            tags,
            slug: self.slug,
            created_at: self.created_at,
            category: CategoryRef {
                id: self.category_id,
                name: self.category_name,
                slug: self.category_slug,
            },
        })
    }
}

/// Which bookmarks a list or search returns.
#[derive(Debug, Clone, Default)]
pub struct Filter<'a> {
    /// Only this category slug.
    pub category: Option<&'a str>,
    /// Only bookmarks whose title or description contains this text
    /// (folded with [`search_fold`] here).
    pub text: Option<&'a str>,
}

impl Filter<'_> {
    fn where_clause(&self) -> (String, Vec<SqlValue>) {
        let mut clauses = Vec::new();
        let mut params = Vec::new();
        if let Some(category) = self.category {
            params.push(SqlValue::from(category));
            clauses.push(format!("c.slug = ?{}", params.len()));
        }
        if let Some(text) = self.text {
            params.push(SqlValue::Text(search_fold(text)));
            let n = params.len();
            clauses.push(format!(
                "(instr(r.title_fold, ?{n}) > 0 OR instr(coalesce(r.description_fold, ''), ?{n}) > 0)"
            ));
        }
        if clauses.is_empty() {
            (String::new(), params)
        } else {
            (format!(" WHERE {}", clauses.join(" AND ")), params)
        }
    }
}

async fn select(
    host: &dyn Host,
    sql: &str,
    params: &[SqlValue],
) -> Result<Vec<Bookmark>, HostError> {
    host.query(sql, params)
        .await?
        .into_iter()
        .map(|row| decode::<BookmarkRow>(row)?.into_bookmark())
        .collect()
}

/// A page of bookmarks, newest first (ties: higher id first).
///
/// # Errors
/// [`HostError::Storage`].
pub async fn list(
    host: &dyn Host,
    filter: &Filter<'_>,
    limit: u32,
    offset: u32,
) -> Result<Vec<Bookmark>, HostError> {
    let (clause, mut params) = filter.where_clause();
    let n = params.len();
    let sql = format!(
        "{SELECT}{clause} ORDER BY r.created_at DESC, r.id DESC LIMIT ?{} OFFSET ?{}",
        n + 1,
        n + 2
    );
    params.push(SqlValue::Integer(i64::from(limit)));
    params.push(SqlValue::Integer(i64::from(offset)));
    select(host, &sql, &params).await
}

/// How many bookmarks match `filter`.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn count(host: &dyn Host, filter: &Filter<'_>) -> Result<u64, HostError> {
    let (clause, params) = filter.where_clause();
    let sql = format!(
        "SELECT count(*) AS n FROM resources r JOIN categories c ON c.id = r.category_id{clause}"
    );
    let rows = host.query(&sql, &params).await?;
    let n = rows
        .first()
        .and_then(|r| r.get("n"))
        .and_then(serde_json::Value::as_u64);
    n.ok_or(HostError::Storage)
}

/// Every bookmark, newest first (the OKF export).
///
/// # Errors
/// [`HostError::Storage`].
pub async fn all(host: &dyn Host) -> Result<Vec<Bookmark>, HostError> {
    let sql = format!("{SELECT} ORDER BY r.created_at DESC, r.id DESC");
    select(host, &sql, &[]).await
}

async fn one(
    host: &dyn Host,
    column: &str,
    value: SqlValue,
) -> Result<Option<Bookmark>, HostError> {
    let sql = format!("{SELECT} WHERE r.{column} = ?1");
    Ok(select(host, &sql, &[value]).await?.into_iter().next())
}

/// The bookmark with this id.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn by_id(host: &dyn Host, id: i64) -> Result<Option<Bookmark>, HostError> {
    one(host, "id", SqlValue::Integer(id)).await
}

/// The bookmark with this slug.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn by_slug(host: &dyn Host, slug: &str) -> Result<Option<Bookmark>, HostError> {
    one(host, "slug", slug.into()).await
}

/// The bookmark with this exact URL.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn by_url(host: &dyn Host, url: &str) -> Result<Option<Bookmark>, HostError> {
    one(host, "url", url.into()).await
}

/// The stored fields of a bookmark write.
#[derive(Debug, Clone)]
pub struct Fields<'a> {
    /// Title.
    pub title: &'a str,
    /// Description.
    pub description: Option<&'a str>,
    /// Category id.
    pub category_id: i64,
    /// Tags.
    pub tags: &'a [String],
}

impl Fields<'_> {
    fn params(&self) -> Result<Vec<SqlValue>, HostError> {
        let tags = serde_json::to_string(self.tags).map_err(|_| HostError::Storage)?;
        Ok(vec![
            self.title.into(),
            self.description.map(str::to_owned).into(),
            SqlValue::Integer(self.category_id),
            tags.into(),
            search_fold(self.title).into(),
            self.description.map(search_fold).into(),
        ])
    }
}

/// Insert a new bookmark; returns its id.
///
/// # Errors
/// [`HostError::Constraint`] when the URL or slug exists.
pub async fn insert(
    host: &dyn Host,
    url: &str,
    slug: &str,
    created_at: &str,
    fields: &Fields<'_>,
) -> Result<i64, HostError> {
    let mut params = fields.params()?;
    params.extend([url.into(), slug.into(), created_at.into()]);
    let rows = host
        .query(
            "INSERT INTO resources (title, description, category_id, tags, title_fold, \
             description_fold, url, slug, created_at, type) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'Link') RETURNING id",
            &params,
        )
        .await?;
    rows.first()
        .and_then(|r| r.get("id"))
        .and_then(serde_json::Value::as_i64)
        .ok_or(HostError::Storage)
}

/// Overwrite the changeable fields of bookmark `id`; false when it does not exist.
///
/// # Errors
/// [`HostError::Storage`] or [`HostError::Constraint`].
pub async fn update(host: &dyn Host, id: i64, fields: &Fields<'_>) -> Result<bool, HostError> {
    let mut params = fields.params()?;
    params.push(SqlValue::Integer(id));
    let changed = host
        .execute(
            "UPDATE resources SET title = ?1, description = ?2, category_id = ?3, tags = ?4, \
             title_fold = ?5, description_fold = ?6 WHERE id = ?7",
            &params,
        )
        .await?;
    Ok(changed > 0)
}

/// Delete bookmark `id`; false when it does not exist.
///
/// # Errors
/// [`HostError::Storage`].
pub async fn delete(host: &dyn Host, id: i64) -> Result<bool, HostError> {
    let changed = host
        .execute(
            "DELETE FROM resources WHERE id = ?1",
            &[SqlValue::Integer(id)],
        )
        .await?;
    Ok(changed > 0)
}

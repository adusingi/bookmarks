//! The JSON export: one object with the rows as Postgres' `json_agg` writes
//! them (column names, `tags` as an array, `seeded` as a boolean):
//!
//! ```sql
//! SELECT json_build_object(
//!   'categories', (SELECT coalesce(json_agg(c ORDER BY c.id), '[]') FROM categories c),
//!   'resources', (SELECT coalesce(json_agg(r ORDER BY r.id), '[]') FROM resources r),
//!   'sequences', json_build_object(
//!     'categories', (SELECT last_value FROM categories_id_seq),
//!     'resources', (SELECT last_value FROM resources_id_seq)));
//! ```

use serde::Deserialize;

use crate::ImportError;
use crate::model::{CategoryRow, Dataset, ResourceRow};

#[derive(Deserialize)]
struct Export {
    categories: Vec<Category>,
    resources: Vec<Resource>,
    #[serde(default)]
    sequences: Option<Sequences>,
}

#[derive(Deserialize)]
struct Sequences {
    categories: Option<i64>,
    resources: Option<i64>,
}

#[derive(Deserialize)]
struct Category {
    id: i64,
    name: String,
    slug: String,
    seeded: bool,
    created_at: String,
}

#[derive(Deserialize)]
struct Resource {
    id: i64,
    url: String,
    title: String,
    description: Option<String>,
    category_id: i64,
    #[serde(rename = "type")]
    kind: String,
    tags: Vec<String>,
    slug: String,
    created_at: String,
}

/// Parse a JSON export.
///
/// # Errors
/// [`ImportError`] with serde's location of the first problem.
pub fn parse_json(text: &str) -> Result<Dataset, ImportError> {
    let export: Export =
        serde_json::from_str(text).map_err(|e| ImportError(format!("JSON export: {e}")))?;
    let sequences = export.sequences.unwrap_or(Sequences {
        categories: None,
        resources: None,
    });
    Ok(Dataset {
        categories: export
            .categories
            .into_iter()
            .map(|c| CategoryRow {
                id: c.id,
                name: c.name,
                slug: c.slug,
                seeded: c.seeded,
                created_at: c.created_at,
            })
            .collect(),
        resources: export
            .resources
            .into_iter()
            .map(|r| ResourceRow {
                id: r.id,
                url: r.url,
                title: r.title,
                description: r.description,
                category_id: r.category_id,
                kind: r.kind,
                tags: r.tags,
                slug: r.slug,
                created_at: r.created_at,
            })
            .collect(),
        categories_seq: sequences.categories,
        resources_seq: sequences.resources,
    })
}

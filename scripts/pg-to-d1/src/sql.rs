//! D1 SQL for a [`Dataset`]: one `INSERT` per row (D1 limits statement
//! size), explicit ids, canonical `created_at`, search fold columns.

use std::fmt::Write as _;

use bookmarks_core::{normalize_timestamp, search_fold};

use crate::ImportError;
use crate::model::Dataset;

/// A SQLite string literal.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn quote_opt(text: Option<&str>) -> String {
    text.map_or_else(|| "NULL".to_owned(), quote)
}

fn timestamp(text: &str, what: &str) -> Result<String, ImportError> {
    normalize_timestamp(text)
        .map_err(|_| ImportError(format!("{what}: created_at {text:?} is not a timestamp")))
}

/// Keep the sequence at least `value`, so ids deleted in Postgres are not
/// handed out again (D1 `AUTOINCREMENT` keeps its counter in `sqlite_sequence`).
fn sequence(out: &mut String, table: &str, value: i64) {
    let _ = writeln!(
        out,
        "INSERT INTO sqlite_sequence (name, seq) SELECT '{table}', 0 \
         WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = '{table}');"
    );
    let _ = writeln!(
        out,
        "UPDATE sqlite_sequence SET seq = max(seq, {value}) WHERE name = '{table}';"
    );
}

/// The import SQL. Run it once on a fresh D1 database with the migrations
/// applied: it replaces the seeded categories, and its first statement
/// fails (a foreign-key error) when the database already has bookmarks.
///
/// # Errors
/// [`ImportError`] when a `created_at` is not a timestamp.
pub fn to_sql(data: &Dataset) -> Result<String, ImportError> {
    let mut out = String::new();
    out.push_str(
        "-- Bookmarks: Postgres -> D1 import (scripts/pg-to-d1). Run once on a fresh database.\n\
         -- Fails on the first statement when the database already has bookmarks.\n",
    );
    out.push_str("DELETE FROM categories;\n");
    for c in &data.categories {
        let created = timestamp(&c.created_at, &format!("category {}", c.id))?;
        let _ = writeln!(
            out,
            "INSERT INTO categories (id, name, slug, seeded, created_at) VALUES ({}, {}, {}, {}, {});",
            c.id,
            quote(&c.name),
            quote(&c.slug),
            u8::from(c.seeded),
            quote(&created)
        );
    }
    for r in &data.resources {
        let created = timestamp(&r.created_at, &format!("resource {}", r.id))?;
        let tags = serde_json::to_string(&r.tags)
            .map_err(|e| ImportError(format!("resource {}: tags: {e}", r.id)))?;
        let _ = writeln!(
            out,
            "INSERT INTO resources (id, url, title, description, category_id, type, tags, slug, \
             created_at, title_fold, description_fold) VALUES ({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {});",
            r.id,
            quote(&r.url),
            quote(&r.title),
            quote_opt(r.description.as_deref()),
            r.category_id,
            quote(&r.kind),
            quote(&tags),
            quote(&r.slug),
            quote(&created),
            quote(&search_fold(&r.title)),
            quote_opt(r.description.as_deref().map(search_fold).as_deref()),
        );
    }
    let max_cat = data.categories.iter().map(|c| c.id).max().unwrap_or(0);
    let max_res = data.resources.iter().map(|r| r.id).max().unwrap_or(0);
    sequence(
        &mut out,
        "categories",
        data.categories_seq.unwrap_or(0).max(max_cat),
    );
    sequence(
        &mut out,
        "resources",
        data.resources_seq.unwrap_or(0).max(max_res),
    );
    Ok(out)
}

//! The import report: rows that break the newer `bookmarks-core` rules.
//! They are imported unchanged (D6); the owner decides what to do with them.

use bookmarks_core::{
    CategoryInput, concept_slug, validate_description, validate_title, validate_url,
};

use crate::model::Dataset;

/// One rule a row breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// `categories` or `resources`.
    pub table: &'static str,
    /// The row id.
    pub id: i64,
    /// A stable code: a `bookmarks-core` error code, or `slug_differs`,
    /// `unknown_type`, `missing_category`.
    pub code: String,
    /// What it means for the row.
    pub message: String,
}

fn finding(table: &'static str, id: i64, code: &str, message: impl Into<String>) -> Finding {
    Finding {
        table,
        id,
        code: code.to_owned(),
        message: message.into(),
    }
}

/// Every finding, categories first, in input order.
#[must_use]
pub fn report(data: &Dataset) -> Vec<Finding> {
    let mut out = Vec::new();
    for c in &data.categories {
        let input = CategoryInput {
            name: c.name.clone(),
            slug: c.slug.clone(),
        };
        if let Err(e) = input.validate() {
            out.push(finding("categories", c.id, e.code(), e.to_string()));
        }
    }
    for r in &data.resources {
        let checks = [
            validate_url("url", &r.url),
            validate_title(&r.title),
            r.description
                .as_deref()
                .map_or(Ok(()), validate_description),
        ];
        for e in checks.into_iter().filter_map(Result::err) {
            out.push(finding(
                "resources",
                r.id,
                e.code(),
                format!("{e}; the API can read and delete this bookmark, not edit it"),
            ));
        }
        if let Some(i) = r.tags.iter().position(String::is_empty) {
            out.push(finding(
                "resources",
                r.id,
                "tag_empty",
                format!("tag {i} is empty"),
            ));
        }
        if r.kind != "Link" {
            out.push(finding(
                "resources",
                r.id,
                "unknown_type",
                format!("type is {:?}", r.kind),
            ));
        }
        let expected = concept_slug(&r.title, &r.url);
        if r.slug != expected {
            out.push(finding(
                "resources",
                r.id,
                "slug_differs",
                format!(
                    "slug {:?} is kept; today's rule would give {expected:?} (the title changed after saving)",
                    r.slug
                ),
            ));
        }
        if !data.categories.iter().any(|c| c.id == r.category_id) {
            out.push(finding(
                "resources",
                r.id,
                "missing_category",
                format!(
                    "category {} is not in the export; the import will fail",
                    r.category_id
                ),
            ));
        }
    }
    out
}

//! Postgres → D1 for Bookmarks (map decision D6: no data loss).
//!
//! Reads the two tables from `pg_dump --data-only` (plain format, `COPY`
//! blocks; the default) or from a JSON export, and writes D1 SQL that keeps
//! every id, url, title, description, category, type, tag, slug and
//! `created_at` instant identical. `created_at` is written in the canonical
//! D1 text form (UTC, microseconds), which is the same instant. The search
//! fold columns are computed with `bookmarks_core::search_fold`.
//!
//! Rows that break the newer `bookmarks-core` rules (for example a
//! `mailto:` URL) are imported as they are and listed in the report. The
//! importer never drops or rewrites a row; input it cannot read is an error.

mod dump;
mod json;
mod model;
mod report;
mod sql;

pub use dump::parse_dump;
pub use json::parse_json;
pub use model::{CategoryRow, Dataset, ResourceRow};
pub use report::{Finding, report};
pub use sql::to_sql;

/// A dump or export that cannot be imported, with the place and reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError(pub String);

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImportError {}

/// Parse `text` as a JSON export when it starts with `{`, else as a dump.
///
/// # Errors
/// [`ImportError`] naming the first problem.
pub fn parse(text: &str) -> Result<Dataset, ImportError> {
    if text.trim_start().starts_with('{') {
        parse_json(text)
    } else {
        parse_dump(text)
    }
}

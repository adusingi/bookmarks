//! D1 access: every SQL statement of the Worker lives in this module. The
//! same SQL runs on D1 and, in tests, on SQLite with the same migrations.

pub mod bookmarks;
pub mod categories;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::host::{HostError, Row};
use bookmarks_tools::ToolError;

/// Turn a row into a typed record. A shape mismatch is a storage failure.
pub(crate) fn decode<T: DeserializeOwned>(row: Row) -> Result<T, HostError> {
    serde_json::from_value(Value::Object(row)).map_err(|_| HostError::Storage)
}

/// The tool error for a platform failure. A constraint failure that a
/// pre-check did not catch (a race between two writes) is a conflict.
impl From<HostError> for ToolError {
    fn from(err: HostError) -> Self {
        match err {
            HostError::Constraint => {
                Self::conflict("The change clashes with another record; reload and retry")
            }
            HostError::Storage | HostError::Upstream | HostError::Timeout => Self::internal(),
        }
    }
}

/// The canonical `created_at` text of "now" (see `bookmarks_core::format_micros`).
#[must_use]
pub fn now_text(now_ms: i64) -> String {
    bookmarks_core::format_micros(now_ms.saturating_mul(1000))
}

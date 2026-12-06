//! Input limits. Lengths of text fields count UTF-16 code units, like the
//! TS (zod) `.min()`/`.max()` checks they replace, so a value valid before is
//! valid now.

pub use crate::metadata::MAX_HTML_BYTES;
pub use crate::slug::{MAX_CONCEPT_SLUG_LEN, MAX_SLUG_BASE_LEN};
pub use crate::url_rules::MAX_URL_BYTES;

/// Longest title, in UTF-16 code units.
pub const MAX_TITLE_LEN: usize = 500;

/// Longest description, in UTF-16 code units.
pub const MAX_DESCRIPTION_LEN: usize = 1000;

/// Longest category name, in UTF-16 code units.
pub const MAX_CATEGORY_NAME_LEN: usize = 100;

/// Longest category slug, in characters (`[a-z0-9-]` only).
pub const MAX_CATEGORY_SLUG_LEN: usize = 50;

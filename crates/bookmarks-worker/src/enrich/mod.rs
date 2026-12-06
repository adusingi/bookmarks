//! Enrichment on save (moved from the old capture bot): page metadata and the
//! AI category pick. Every failure falls back (domain title, category
//! `other`) and is reported as a note; it never blocks a save.

pub mod ai;
pub mod page;

pub use ai::{Pick, pick_category};
pub use page::{Found, lookup};

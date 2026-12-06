//! Pure domain logic of Bookmarks: URL rules, slugs, OKF concepts and render,
//! page-metadata parse, AI category-reply parse, input limits.
//!
//! No I/O, no async, no clock. Builds natively and for `wasm32-unknown-unknown`.
//! Behaviour is pinned to the old TypeScript code by golden fixtures in
//! `fixtures/` (see the crate README for every intended difference).

mod category_reply;
mod concept;
mod error;
pub mod js;
pub mod limits;
mod metadata;
mod render;
mod search;
mod slug;
mod timestamp;
mod types;
mod url_rules;
mod weather;

pub use category_reply::{FALLBACK_CATEGORY, extract_category_slug, truncate_description};
pub use concept::{
    BuildConceptInput, ConceptKind, OkfConcept, build_okf_concept, validate_description,
    validate_title,
};
pub use error::Error;
pub use metadata::{PageMetadata, parse_html_metadata};
pub use render::{
    PopulatedCategory, RenderCategory, RenderLink, link_file_name, render_category_index,
    render_link_concept, render_root_index,
};
pub use search::search_fold;
pub use slug::{concept_slug, slugify};
pub use timestamp::{format_micros, normalize_timestamp, parse_micros, to_js_iso};
pub use types::{
    Bookmark, BookmarkPatch, Category, CategoryInput, CategoryRef, NewBookmark,
    validate_category_slug,
};
pub use url_rules::{EnrichmentPath, domain, enrichment_path, validate_url};
pub use weather::{WeatherLabel, decode_wmo};

//! JSON Schema snapshots of the public types, for review. They become the
//! REST (OpenAPI), MCP, UTCP and A2A schemas in later tickets.
//!
//! Regenerate after a deliberate change:
//! `UPDATE_SCHEMAS=1 cargo test -p bookmarks-core --test schema`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use bookmarks_core::{
    Bookmark, BookmarkPatch, BuildConceptInput, Category, CategoryInput, EnrichmentPath,
    NewBookmark, OkfConcept, PageMetadata,
};
use schemars::{JsonSchema, schema_for};

fn check<T: JsonSchema>(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("schemas")
        .join(format!("{name}.json"));
    let got = serde_json::to_string_pretty(&schema_for!(T)).unwrap() + "\n";
    if std::env::var_os("UPDATE_SCHEMAS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        got == want,
        "{name} schema changed; review and run with UPDATE_SCHEMAS=1.\n{got}"
    );
}

#[test]
fn record_schemas() {
    check::<Bookmark>("bookmark");
    check::<Category>("category");
    check::<OkfConcept>("okf_concept");
    check::<PageMetadata>("page_metadata");
    check::<EnrichmentPath>("enrichment_path");
}

#[test]
fn input_schemas() {
    check::<NewBookmark>("new_bookmark");
    check::<BookmarkPatch>("bookmark_patch");
    check::<CategoryInput>("category_input");
    check::<BuildConceptInput>("build_concept_input");
}

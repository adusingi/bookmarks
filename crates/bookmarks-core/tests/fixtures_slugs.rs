//! `fixtures/slugs.json`: every slug must be byte-identical to the TS code (D6).
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

mod common;

use bookmarks_core::{concept_slug, slugify};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    slugify: Vec<SlugifyCase>,
    concept_slug: Vec<ConceptCase>,
}

#[derive(Deserialize)]
struct SlugifyCase {
    input: String,
    slug: String,
}

#[derive(Deserialize)]
struct ConceptCase {
    title: String,
    url: String,
    slug: String,
}

#[test]
fn slugs_match_typescript() {
    let f: Fixture = common::fixture("slugs.json");
    assert!(!f.slugify.is_empty() && !f.concept_slug.is_empty());
    for c in &f.slugify {
        assert_eq!(slugify(&c.input), c.slug, "slugify({:?})", c.input);
    }
    for c in &f.concept_slug {
        assert_eq!(
            concept_slug(&c.title, &c.url),
            c.slug,
            "conceptSlug({:?}, {:?})",
            c.title,
            c.url
        );
    }
}

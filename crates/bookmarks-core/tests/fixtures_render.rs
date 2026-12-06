//! `fixtures/render.json`: OKF markdown must be byte-identical to the TS code.
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

mod common;

use bookmarks_core::{
    PopulatedCategory, RenderCategory, RenderLink, render_category_index, render_link_concept,
    render_root_index,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    link: Vec<LinkCase>,
    category_index: Vec<CategoryCase>,
    root_index: Vec<RootCase>,
}

#[derive(Deserialize)]
struct LinkCase {
    name: String,
    link: RenderLink,
    text: String,
}

#[derive(Deserialize)]
struct CategoryCase {
    name: String,
    category: RenderCategory,
    links: Vec<RenderLink>,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RootCase {
    name: String,
    source_label: String,
    generated_at: String,
    populated: Vec<PopulatedCategory>,
    total_links: usize,
    text: String,
}

/// Intended difference (crate README): TS splits surrogate pairs (invalid
/// YAML / U+FFFD); Rust cuts at a char boundary. `(name, TS text, Rust text)`
/// as a replacement inside the fixture text.
const KNOWN_DIFFS: [(&str, &str, &str); 1] =
    [("description_cut_splits_emoji", "\\ud83d…\"", "…\"")];

#[test]
fn render_matches_typescript() {
    let f: Fixture = common::fixture("render.json");
    let mut seen_diffs = 0;
    for c in &f.link {
        let want = match KNOWN_DIFFS.iter().find(|d| d.0 == c.name) {
            Some((_, ts, rust)) => {
                assert!(
                    c.text.contains(ts),
                    "{}: TS changed; drop the known diff",
                    c.name
                );
                seen_diffs += 1;
                c.text.replacen(ts, rust, 1)
            }
            None => c.text.clone(),
        };
        assert_eq!(render_link_concept(&c.link), want, "link {}", c.name);
    }
    assert_eq!(seen_diffs, KNOWN_DIFFS.len());
    for c in &f.category_index {
        let got = render_category_index(&c.category, &c.links);
        assert_eq!(got, c.text, "category {}", c.name);
    }
    for c in &f.root_index {
        let got = render_root_index(
            &c.source_label,
            &c.generated_at,
            &c.populated,
            c.total_links,
        );
        assert_eq!(got, c.text, "root {}", c.name);
    }
}

//! `fixtures/category-reply.json`, `fixtures/enrichment.json` and
//! `fixtures/weather.json`: the small agent helpers and the WMO table.
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

mod common;

use bookmarks_core::{
    EnrichmentPath, decode_wmo, enrichment_path, extract_category_slug, truncate_description,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Replies {
    slugs: Vec<String>,
    extract_slug: Vec<ExtractCase>,
    truncate_description: Vec<TruncateCase>,
}

#[derive(Deserialize)]
struct ExtractCase {
    raw: String,
    slug: String,
}

#[derive(Deserialize)]
struct TruncateCase {
    input: Option<String>,
    output: Option<String>,
}

#[test]
fn category_reply_matches_typescript() {
    let f: Replies = common::fixture("category-reply.json");
    for c in &f.extract_slug {
        assert_eq!(
            extract_category_slug(&c.raw, &f.slugs),
            c.slug,
            "{:?}",
            c.raw
        );
    }
    // Intended difference (crate README): TS splits surrogate pairs (invalid
    // YAML / U+FFFD); Rust cuts at a char boundary. TS rows that end in
    // U+FFFD + "..." are expected without the U+FFFD.
    let mut seen_diffs = 0;
    for c in &f.truncate_description {
        let want = c.output.as_ref().map(|out| {
            if out.ends_with("\u{FFFD}...") {
                seen_diffs += 1;
                out.replace("\u{FFFD}...", "...")
            } else {
                out.clone()
            }
        });
        assert_eq!(
            truncate_description(c.input.as_deref()),
            want,
            "{:?}",
            c.input
        );
    }
    assert_eq!(seen_diffs, 2, "the two surrogate-splitting rows");
}

#[derive(Deserialize)]
struct Enrichment {
    cases: Vec<EnrichCase>,
}

#[derive(Deserialize)]
struct EnrichCase {
    url: String,
    path: EnrichmentPath,
}

/// Intended differences (crate README): Rust matches the host, not a regex
/// anywhere in the string. `(url, rust path)`.
const ENRICH_DIFFS: [(&str, EnrichmentPath); 6] = [
    (
        "https://www.youtube.com/watch?feature=share&v=abc",
        EnrichmentPath::Youtube,
    ),
    ("https://YOUTUBE.com/watch?v=abc", EnrichmentPath::Youtube),
    ("https://www.netflix.com/title/1", EnrichmentPath::Web),
    ("https://www.dropbox.com/s/abc", EnrichmentPath::Web),
    ("https://example.com/?ref=youtube.com", EnrichmentPath::Web),
    ("https://notyoutube.com/watch?v=abc", EnrichmentPath::Web),
];

#[test]
fn enrichment_matches_typescript() {
    let f: Enrichment = common::fixture("enrichment.json");
    let mut seen_diffs = 0;
    for c in &f.cases {
        let got = enrichment_path(&c.url);
        if let Some((_, want)) = ENRICH_DIFFS.iter().find(|d| d.0 == c.url) {
            assert_ne!(got, c.path, "{}: TS agrees now; drop the known diff", c.url);
            assert_eq!(got, *want, "{}", c.url);
            seen_diffs += 1;
        } else {
            assert_eq!(got, c.path, "{}", c.url);
        }
    }
    assert_eq!(seen_diffs, ENRICH_DIFFS.len());
}

#[derive(Deserialize)]
struct Weather {
    cases: Vec<WeatherCase>,
}

#[derive(Deserialize)]
struct WeatherCase {
    code: i64,
    label: String,
    icon: String,
}

#[test]
fn weather_matches_typescript() {
    let f: Weather = common::fixture("weather.json");
    assert!(f.cases.len() > 100);
    for c in &f.cases {
        let got = decode_wmo(c.code);
        assert_eq!(
            (got.label, got.icon),
            (c.label.as_str(), c.icon.as_str()),
            "{}",
            c.code
        );
    }
}

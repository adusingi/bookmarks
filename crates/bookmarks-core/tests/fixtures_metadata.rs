//! `fixtures/metadata.json`: title and description from the saved pages in
//! `fixtures/html/`, against cheerio's results.
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

mod common;

use bookmarks_core::parse_html_metadata;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    file: String,
    url: String,
    title: String,
    description: Option<String>,
}

/// Intended differences (crate README): Rust reads only the `<head>`.
/// `(file, rust title, rust description)`.
const KNOWN_DIFFS: [(&str, &str, Option<&str>); 2] = [
    // cheerio concatenates every <title>, SVG icon titles in <body> included.
    ("svg-titles-in-body.html", "Icon gallery", None),
    // Meta tags after <body> are ignored.
    ("meta-in-body.html", "Head title", None),
];

#[test]
fn metadata_matches_typescript() {
    let f: Fixture = common::fixture("metadata.json");
    let mut seen_diffs = 0;
    for c in &f.cases {
        let path = common::fixtures_dir().join("html").join(&c.file);
        let html = std::fs::read_to_string(&path).expect("read html");
        let got = parse_html_metadata(&html, &c.url);
        let got = (got.title.as_str(), got.description.as_deref());
        if let Some((_, title, description)) = KNOWN_DIFFS.iter().find(|d| d.0 == c.file) {
            assert_ne!(
                (c.title.as_str(), c.description.as_deref()),
                got,
                "{}",
                c.file
            );
            assert_eq!(got, (*title, *description), "{}", c.file);
            seen_diffs += 1;
            continue;
        }
        assert_eq!(
            got,
            (c.title.as_str(), c.description.as_deref()),
            "{} ({})",
            c.file,
            c.url
        );
    }
    assert_eq!(seen_diffs, KNOWN_DIFFS.len());
}

//! `fixtures/concepts.json`: `buildOkfConcept` results and error fields.
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

mod common;

use bookmarks_core::{BuildConceptInput, build_okf_concept};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    input: BuildConceptInput,
    ok: bool,
    concept: Option<serde_json::Value>,
    field: Option<String>,
}

/// Intended differences (crate README): TS accepts any URL `new URL()`
/// parses; Rust accepts only http(s), so these are rejected on `resource`.
const KNOWN_DIFFS: [(&str, &str); 3] = [
    ("mailto_url", "unsupported_url_scheme"),
    ("javascript_url", "unsupported_url_scheme"),
    ("ftp_url", "unsupported_url_scheme"),
];

#[test]
fn concepts_match_typescript() {
    let f: Fixture = common::fixture("concepts.json");
    let mut seen_diffs = 0;
    for c in &f.cases {
        let got = build_okf_concept(&c.input);
        if let Some((_, code)) = KNOWN_DIFFS.iter().find(|(n, _)| *n == c.name) {
            assert!(c.ok, "{}: TS now rejects it; drop the known diff", c.name);
            let err = got.expect_err(&c.name);
            assert_eq!((err.code(), err.field().as_str()), (*code, "resource"));
            seen_diffs += 1;
            continue;
        }
        match (c.ok, got) {
            (true, Ok(concept)) => {
                let json = serde_json::to_value(&concept).expect("serialize");
                assert_eq!(Some(&json), c.concept.as_ref(), "{}", c.name);
            }
            (false, Err(err)) => {
                assert_eq!(Some(err.field()), c.field, "{}: {}", c.name, err.code());
            }
            (want, got) => panic!("{}: TS ok={want}, Rust {got:?}", c.name),
        }
    }
    assert_eq!(seen_diffs, KNOWN_DIFFS.len());
}

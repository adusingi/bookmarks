//! Slug properties over arbitrary Unicode input.
#![allow(missing_docs, clippy::expect_used, clippy::unwrap_used)]

use bookmarks_core::limits::{MAX_CONCEPT_SLUG_LEN, MAX_SLUG_BASE_LEN};
use bookmarks_core::{concept_slug, parse_html_metadata, slugify};
use proptest::prelude::*;

fn slug_chars_ok(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

proptest! {
    #[test]
    fn slugify_is_bounded_and_clean(title in any::<String>()) {
        let s = slugify(&title);
        prop_assert!(s.len() <= MAX_SLUG_BASE_LEN);
        prop_assert!(slug_chars_ok(&s));
        prop_assert!(!s.starts_with('-') && !s.ends_with('-'));
        prop_assert!(!s.contains("--"));
        prop_assert_eq!(slugify(&s), s.clone(), "a slug is its own slug");
    }

    #[test]
    fn concept_slug_is_stable_and_bounded(title in any::<String>(), url in any::<String>()) {
        let a = concept_slug(&title, &url);
        prop_assert_eq!(&a, &concept_slug(&title, &url));
        prop_assert!(a.len() <= MAX_CONCEPT_SLUG_LEN);
        prop_assert!(a.len() >= 2 + 7 && a.as_bytes()[a.len() - 8] == b'-');
        prop_assert!(slug_chars_ok(&a));
    }

    #[test]
    fn metadata_never_panics(html in any::<String>()) {
        let meta = parse_html_metadata(&html, "https://example.com/");
        prop_assert!(!meta.title.is_empty());
    }
}

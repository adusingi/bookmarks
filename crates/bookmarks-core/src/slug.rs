//! Slugs, byte-identical to `lib/okf/slug.ts` (map decision D6: production
//! slugs must not change).

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// Longest title part of a slug, in characters (all ASCII by then).
pub const MAX_SLUG_BASE_LEN: usize = 60;

/// Longest concept slug: the title part, a dash and 7 hex characters.
pub const MAX_CONCEPT_SLUG_LEN: usize = MAX_SLUG_BASE_LEN + 1 + HASH_LEN;

const HASH_LEN: usize = 7;

/// Slugify a string for a file path or concept id.
///
/// Same steps, in the same order, as the TypeScript `slugify`:
/// `toLowerCase()`, `normalize("NFKD")`, remove U+0300..=U+036F, turn each
/// run of characters outside `[a-z0-9]` into one `-`, trim dashes, keep the
/// first 60 characters, trim trailing dashes again.
///
/// Lower-casing comes first, as in JS: `"ℌ"` has no lower-case form, so its
/// NFKD form `"H"` is upper-case and becomes a dash.
#[must_use]
pub fn slugify(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_dash = false;
    let folded = value
        .to_lowercase()
        .nfkd()
        .filter(|c| !('\u{300}'..='\u{36F}').contains(c))
        .collect::<String>();
    for c in folded.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(c);
        } else {
            pending_dash = true;
        }
    }
    // Only ASCII is left, so a byte cut equals the JS UTF-16 cut.
    out.truncate(MAX_SLUG_BASE_LEN);
    let trimmed = out.trim_end_matches('-').len();
    out.truncate(trimmed);
    out
}

/// The first 7 hex characters of SHA-256 over the UTF-8 bytes of `url`.
fn short_hash(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    let mut hex = String::with_capacity(8);
    for byte in digest.iter().take(4) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.truncate(HASH_LEN);
    hex
}

/// Stable, unique concept slug: `<title-slug>-<url-hash>`, with `link` when
/// the title gives an empty slug. Independent of any database id.
#[must_use]
pub fn concept_slug(title: &str, url: &str) -> String {
    let base = slugify(title);
    let base = if base.is_empty() { "link" } else { &base };
    format!("{base}-{}", short_hash(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(slugify("Café au lait"), "cafe-au-lait");
        assert_eq!(slugify("-a--b-"), "a-b");
        assert_eq!(slugify("東京"), "");
        assert!(concept_slug("", "https://example.com").starts_with("link-"));
    }

    #[test]
    fn cut_then_trim_trailing_dash() {
        let title = format!("{} b", "a".repeat(59));
        assert_eq!(slugify(&title), "a".repeat(59));
    }
}

//! The AI category reply (`extractSlug`) and the description cut
//! (`truncateDescription`) from `agent/parser.ts`.

use std::fmt;

use serde::Deserializer;
use serde::de::{IgnoredAny, MapAccess, Visitor};

use crate::js::{utf16_len, utf16_prefix};
use crate::limits::MAX_DESCRIPTION_LEN;

/// The category used when nothing else fits.
pub const FALLBACK_CATEGORY: &str = "other";

/// Reads a JSON object and keeps the last `slug` value, like `JSON.parse`
/// (the last duplicate key wins). Other values are skipped unparsed, so a
/// lone-surrogate escape elsewhere in the object does not fail the parse.
struct LastSlug(Option<serde_json::Value>);

impl<'de> serde::Deserialize<'de> for LastSlug {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LastSlug;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<LastSlug, A::Error> {
                let mut slug = None;
                while let Some(key) = map.next_key::<String>()? {
                    if key == "slug" {
                        slug = Some(map.next_value::<serde_json::Value>()?);
                    } else {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(LastSlug(slug))
            }
        }
        deserializer.deserialize_map(V)
    }
}

/// The category slug in an AI reply, or `other`.
///
/// Like the TS code: take the text from the first `{` to the last `}`, parse
/// it as JSON, and return its `slug` when that is one of `slugs`. Anything
/// else (no braces, bad JSON, unknown or non-string slug) gives `other`.
#[must_use]
pub fn extract_category_slug<S: AsRef<str>>(raw: &str, slugs: &[S]) -> String {
    let fallback = || FALLBACK_CATEGORY.to_owned();
    let (Some(start), Some(end)) = (raw.find('{'), raw.rfind('}')) else {
        return fallback();
    };
    if end < start {
        return fallback();
    }
    let Ok(LastSlug(Some(serde_json::Value::String(slug)))) =
        serde_json::from_str(&raw[start..=end])
    else {
        return fallback();
    };
    if !slug.is_empty() && slugs.iter().any(|s| s.as_ref() == slug) {
        slug
    } else {
        fallback()
    }
}

/// Cut a description to [`MAX_DESCRIPTION_LEN`] UTF-16 code units: longer
/// text keeps its first 997 units (fewer when that would split a surrogate
/// pair; the partial character is dropped) plus `...`. Empty or missing
/// gives `None`.
#[must_use]
pub fn truncate_description(description: Option<&str>) -> Option<String> {
    let description = description.filter(|d| !d.is_empty())?;
    if utf16_len(description) > MAX_DESCRIPTION_LEN {
        Some(format!(
            "{}...",
            utf16_prefix(description, MAX_DESCRIPTION_LEN - 3)
        ))
    } else {
        Some(description.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_known_slug() {
        let slugs = ["tech", "other"];
        assert_eq!(
            extract_category_slug(r#"x {"slug":"tech"} y"#, &slugs),
            "tech"
        );
        assert_eq!(extract_category_slug("} {", &slugs), "other");
    }

    #[test]
    fn truncates() {
        assert_eq!(truncate_description(Some("")), None);
        let long = "a".repeat(1001);
        assert_eq!(
            truncate_description(Some(&long)).map(|s| s.len()),
            Some(1000)
        );
    }
}

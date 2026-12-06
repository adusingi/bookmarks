//! Stored records and write inputs. JSON field names are camelCase, the same
//! as today's `/api/resources` and `/api/categories` responses (D6).

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::concept::{validate_description, validate_title};
use crate::js::utf16_len;
use crate::limits::{MAX_CATEGORY_NAME_LEN, MAX_CATEGORY_SLUG_LEN};
use crate::{Error, validate_url};

/// A category as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    /// Database id.
    pub id: i64,
    /// Display name, unique.
    pub name: String,
    /// URL slug, unique, `[a-z0-9-]+`.
    pub slug: String,
    /// True for the categories the install starts with.
    pub seeded: bool,
    /// ISO 8601 creation time, stored as text.
    pub created_at: String,
}

/// The short category object embedded in a [`Bookmark`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CategoryRef {
    /// Database id.
    pub id: i64,
    /// Display name.
    pub name: String,
    /// URL slug.
    pub slug: String,
}

/// A saved link as stored and returned by the read API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    /// Database id.
    pub id: i64,
    /// The link URL, unique.
    pub url: String,
    /// The title.
    pub title: String,
    /// The description, if any.
    pub description: Option<String>,
    /// The OKF concept type (`Link`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Tags.
    pub tags: Vec<String>,
    /// The concept slug, unique.
    pub slug: String,
    /// ISO 8601 creation time, stored as text.
    pub created_at: String,
    /// The bookmark's category.
    pub category: CategoryRef,
}

/// Input to save a link. Missing title and description are filled from the
/// page; a missing category is picked by the AI provider (or `other`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewBookmark {
    /// An absolute http(s) URL.
    #[schemars(url, length(max = 8192))]
    pub url: String,
    /// 1 to 500 UTF-16 code units.
    #[serde(default)]
    #[schemars(length(min = 1, max = 500))]
    pub title: Option<String>,
    /// At most 1000 UTF-16 code units.
    #[serde(default)]
    #[schemars(length(max = 1000))]
    pub description: Option<String>,
    /// The slug of an existing category.
    #[serde(default)]
    #[schemars(length(min = 1, max = 50), regex(pattern = r"^[a-z0-9-]+$"))]
    pub category_slug: Option<String>,
}

/// Input to change a link. A missing field keeps its value; a `null`
/// description clears it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookmarkPatch {
    /// New title, 1 to 500 UTF-16 code units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 500))]
    pub title: Option<String>,
    /// New description (at most 1000 UTF-16 code units), or `null` to clear.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<String>")]
    pub description: Option<Option<String>>,
    /// The slug of an existing category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 50), regex(pattern = r"^[a-z0-9-]+$"))]
    pub category_slug: Option<String>,
}

/// Input to create or rename a category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoryInput {
    /// Display name, 1 to 100 UTF-16 code units.
    #[schemars(length(min = 1, max = 100))]
    pub name: String,
    /// URL slug, 1 to 50 characters of `[a-z0-9-]`.
    #[schemars(length(min = 1, max = 50), regex(pattern = r"^[a-z0-9-]+$"))]
    pub slug: String,
}

/// A present field (even `null`) becomes `Some(value)`; serde's `default`
/// gives `None` for a missing one.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

/// Check a category slug: 1 to [`MAX_CATEGORY_SLUG_LEN`] of `[a-z0-9-]`.
///
/// # Errors
/// [`Error::CategorySlugEmpty`], [`Error::CategorySlugTooLong`] or
/// [`Error::InvalidCategorySlug`], naming `field`.
pub fn validate_category_slug(field: &'static str, slug: &str) -> Result<(), Error> {
    if slug.is_empty() {
        return Err(Error::CategorySlugEmpty { field });
    }
    if slug.len() > MAX_CATEGORY_SLUG_LEN {
        return Err(Error::CategorySlugTooLong {
            field,
            max: MAX_CATEGORY_SLUG_LEN,
        });
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(Error::InvalidCategorySlug { field });
    }
    Ok(())
}

impl NewBookmark {
    /// Check every present field; returns the first error.
    ///
    /// # Errors
    /// The first invalid field.
    pub fn validate(&self) -> Result<(), Error> {
        validate_url("url", &self.url)?;
        if let Some(title) = &self.title {
            validate_title(title)?;
        }
        if let Some(description) = &self.description {
            validate_description(description)?;
        }
        if let Some(slug) = &self.category_slug {
            validate_category_slug("categorySlug", slug)?;
        }
        Ok(())
    }
}

impl BookmarkPatch {
    /// Check every present field; returns the first error.
    ///
    /// # Errors
    /// The first invalid field.
    pub fn validate(&self) -> Result<(), Error> {
        if let Some(title) = &self.title {
            validate_title(title)?;
        }
        if let Some(Some(description)) = &self.description {
            validate_description(description)?;
        }
        if let Some(slug) = &self.category_slug {
            validate_category_slug("categorySlug", slug)?;
        }
        Ok(())
    }
}

impl CategoryInput {
    /// Check the name and slug; returns the first error.
    ///
    /// # Errors
    /// The first invalid field.
    pub fn validate(&self) -> Result<(), Error> {
        if self.name.is_empty() {
            return Err(Error::CategoryNameEmpty);
        }
        if utf16_len(&self.name) > MAX_CATEGORY_NAME_LEN {
            return Err(Error::CategoryNameTooLong {
                max: MAX_CATEGORY_NAME_LEN,
            });
        }
        validate_category_slug("slug", &self.slug)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_distinguishes_missing_and_null() {
        let missing: BookmarkPatch = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(missing.description, None);
        let null: BookmarkPatch =
            serde_json::from_str(r#"{"description":null}"#).unwrap_or_default();
        assert_eq!(null.description, Some(None));
    }

    #[test]
    fn category_input_rules() {
        let ok = CategoryInput {
            name: "Japan".into(),
            slug: "japan".into(),
        };
        assert!(ok.validate().is_ok());
        let bad = CategoryInput {
            name: "Japan".into(),
            slug: "Japan".into(),
        };
        assert_eq!(
            bad.validate().map_err(|e| e.code()),
            Err("invalid_category_slug")
        );
        let empty = CategoryInput {
            name: String::new(),
            slug: "x".into(),
        };
        assert_eq!(
            empty.validate().map_err(|e| e.field()),
            Err("name".to_owned())
        );
    }

    #[test]
    fn new_bookmark_checks_present_fields() {
        let nb = NewBookmark {
            url: "https://example.com".into(),
            category_slug: Some(String::new()),
            ..NewBookmark::default()
        };
        assert_eq!(
            nb.validate().map_err(|e| e.code()),
            Err("category_slug_empty")
        );
    }
}

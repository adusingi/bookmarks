//! The OKF v0.1 concept of a saved link (`lib/okf/concept.ts`): every write
//! path builds and validates one before anything is stored.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::js::utf16_len;
use crate::limits::{MAX_DESCRIPTION_LEN, MAX_TITLE_LEN};
use crate::{Error, concept_slug, validate_url};

/// The OKF concept type of a saved link. There is one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub enum ConceptKind {
    /// A curated link.
    #[default]
    Link,
}

/// A validated OKF v0.1 concept for one link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OkfConcept {
    /// Always `Link`.
    #[serde(rename = "type")]
    pub kind: ConceptKind,
    /// 1 to 500 UTF-16 code units.
    pub title: String,
    /// At most 1000 UTF-16 code units, or null.
    pub description: Option<String>,
    /// The link: an absolute http(s) URL.
    pub resource: String,
    /// The slug of the link's category.
    pub category_slug: String,
    /// Non-empty tags. Defaults to `[categorySlug]`.
    pub tags: Vec<String>,
    /// `<title-slug>-<url-hash>`, see [`concept_slug`].
    pub slug: String,
    /// ISO 8601 creation time, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

/// The raw input [`build_okf_concept`] turns into an [`OkfConcept`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuildConceptInput {
    /// The link URL.
    pub url: String,
    /// The title.
    pub title: String,
    /// The description, if any.
    #[serde(default)]
    pub description: Option<String>,
    /// The category slug.
    pub category_slug: String,
    /// Tags; empty or missing means `[categorySlug]`.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

/// Check a title: 1 to [`MAX_TITLE_LEN`] UTF-16 code units.
///
/// # Errors
/// [`Error::TitleEmpty`] or [`Error::TitleTooLong`].
pub fn validate_title(title: &str) -> Result<(), Error> {
    if title.is_empty() {
        return Err(Error::TitleEmpty);
    }
    if utf16_len(title) > MAX_TITLE_LEN {
        return Err(Error::TitleTooLong { max: MAX_TITLE_LEN });
    }
    Ok(())
}

/// Check a description: at most [`MAX_DESCRIPTION_LEN`] UTF-16 code units.
///
/// # Errors
/// [`Error::DescriptionTooLong`].
pub fn validate_description(description: &str) -> Result<(), Error> {
    if utf16_len(description) > MAX_DESCRIPTION_LEN {
        return Err(Error::DescriptionTooLong {
            max: MAX_DESCRIPTION_LEN,
        });
    }
    Ok(())
}

impl OkfConcept {
    /// Validate every field, in the order zod reports them (`title`,
    /// `description`, `resource`, `categorySlug`, `tags`), and return the
    /// first error.
    ///
    /// # Errors
    /// The first invalid field.
    pub fn validate(&self) -> Result<(), Error> {
        validate_title(&self.title)?;
        if let Some(description) = &self.description {
            validate_description(description)?;
        }
        validate_url("resource", &self.resource)?;
        if self.category_slug.is_empty() {
            return Err(Error::CategorySlugEmpty {
                field: "categorySlug",
            });
        }
        if let Some(index) = self.tags.iter().position(String::is_empty) {
            return Err(Error::TagEmpty { index });
        }
        Ok(())
    }
}

/// Assemble a raw link into a validated OKF concept.
///
/// # Errors
/// The first invalid field, see [`OkfConcept::validate`].
pub fn build_okf_concept(input: &BuildConceptInput) -> Result<OkfConcept, Error> {
    let tags = match &input.tags {
        Some(tags) if !tags.is_empty() => tags.clone(),
        _ => vec![input.category_slug.clone()],
    };
    let concept = OkfConcept {
        kind: ConceptKind::Link,
        title: input.title.clone(),
        description: input.description.clone(),
        resource: input.url.clone(),
        category_slug: input.category_slug.clone(),
        tags,
        slug: concept_slug(&input.title, &input.url),
        timestamp: None,
    };
    concept.validate()?;
    Ok(concept)
}

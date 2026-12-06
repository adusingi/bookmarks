//! The one error type of the crate.

/// A validation error. Each variant has a stable snake_case
/// [`code`](Error::code) for the REST and MCP layers, and the input
/// [`field`](Error::field) it is about.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The URL does not parse as an absolute WHATWG URL.
    #[error("{field} is not a valid absolute URL")]
    InvalidUrl {
        /// The input field.
        field: &'static str,
    },
    /// The URL parses, but its scheme is not `http` or `https`.
    #[error("{field} must use http or https")]
    UnsupportedUrlScheme {
        /// The input field.
        field: &'static str,
    },
    /// The URL is longer than [`crate::MAX_URL_BYTES`].
    #[error("{field} is longer than {max} bytes")]
    UrlTooLong {
        /// The input field.
        field: &'static str,
        /// The limit.
        max: usize,
    },
    /// The title is empty.
    #[error("title must not be empty")]
    TitleEmpty,
    /// The title is longer than [`crate::MAX_TITLE_LEN`] UTF-16 code units.
    #[error("title is longer than {max} characters")]
    TitleTooLong {
        /// The limit.
        max: usize,
    },
    /// The description is longer than [`crate::MAX_DESCRIPTION_LEN`].
    #[error("description is longer than {max} characters")]
    DescriptionTooLong {
        /// The limit.
        max: usize,
    },
    /// A category slug is empty.
    #[error("{field} must not be empty")]
    CategorySlugEmpty {
        /// The input field.
        field: &'static str,
    },
    /// A category slug is longer than [`crate::MAX_CATEGORY_SLUG_LEN`].
    #[error("{field} is longer than {max} characters")]
    CategorySlugTooLong {
        /// The input field.
        field: &'static str,
        /// The limit.
        max: usize,
    },
    /// A category slug has characters outside `[a-z0-9-]`.
    #[error("{field} may only contain a-z, 0-9 and -")]
    InvalidCategorySlug {
        /// The input field.
        field: &'static str,
    },
    /// The category name is empty.
    #[error("category name must not be empty")]
    CategoryNameEmpty,
    /// The category name is longer than [`crate::MAX_CATEGORY_NAME_LEN`].
    #[error("category name is longer than {max} characters")]
    CategoryNameTooLong {
        /// The limit.
        max: usize,
    },
    /// A time is not RFC 3339 or Postgres `timestamptz` text.
    #[error("createdAt is not a valid timestamp")]
    InvalidTimestamp,
    /// A tag is empty.
    #[error("tag {index} must not be empty")]
    TagEmpty {
        /// The index of the tag in `tags`.
        index: usize,
    },
}

impl Error {
    /// The stable machine-readable code, for example `invalid_url`.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidUrl { .. } => "invalid_url",
            Self::UnsupportedUrlScheme { .. } => "unsupported_url_scheme",
            Self::UrlTooLong { .. } => "url_too_long",
            Self::TitleEmpty => "title_empty",
            Self::TitleTooLong { .. } => "title_too_long",
            Self::DescriptionTooLong { .. } => "description_too_long",
            Self::CategorySlugEmpty { .. } => "category_slug_empty",
            Self::CategorySlugTooLong { .. } => "category_slug_too_long",
            Self::InvalidCategorySlug { .. } => "invalid_category_slug",
            Self::CategoryNameEmpty => "category_name_empty",
            Self::CategoryNameTooLong { .. } => "category_name_too_long",
            Self::TagEmpty { .. } => "tag_empty",
            Self::InvalidTimestamp => "invalid_timestamp",
        }
    }

    /// The input field the error is about, as a camelCase JSON path, for
    /// example `title`, `resource` or `tags.1` (the same path zod gives).
    #[must_use]
    pub fn field(&self) -> String {
        match self {
            Self::InvalidUrl { field }
            | Self::UnsupportedUrlScheme { field }
            | Self::UrlTooLong { field, .. }
            | Self::CategorySlugEmpty { field }
            | Self::CategorySlugTooLong { field, .. }
            | Self::InvalidCategorySlug { field } => (*field).to_owned(),
            Self::TitleEmpty | Self::TitleTooLong { .. } => "title".to_owned(),
            Self::DescriptionTooLong { .. } => "description".to_owned(),
            Self::CategoryNameEmpty | Self::CategoryNameTooLong { .. } => "name".to_owned(),
            Self::TagEmpty { index } => format!("tags.{index}"),
            Self::InvalidTimestamp => "createdAt".to_owned(),
        }
    }
}

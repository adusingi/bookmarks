//! Tool inputs and outputs. Doc comments are the field descriptions agents
//! see in every interface (OpenAPI, MCP, UTCP). JSON names are camelCase, the
//! same as the records in `bookmarks-core`.

use bookmarks_core::{Bookmark, BookmarkPatch, Category};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// Default page size of list and search.
pub const DEFAULT_LIMIT: u32 = 50;
/// Largest page size of list and search (the old API's cap).
pub const MAX_LIMIT: u32 = 200;
/// Longest search query, in characters.
pub const MAX_QUERY_CHARS: usize = 200;

/// Input of `list_bookmarks`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListBookmarksInput {
    /// Only bookmarks in this category (its slug, for example `japan`).
    /// See `list_categories` for the slugs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Page size, 1 to 200. Default 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 200))]
    pub limit: Option<u32>,
    /// Number of bookmarks to skip, for paging. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

/// Input of `search_bookmarks`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchBookmarksInput {
    /// Text to find in titles and descriptions: case-insensitive, any
    /// language (for example `d1`, `Café` or `東京`), 1 to 200 characters.
    #[schemars(length(min = 1, max = 200))]
    pub q: String,
    /// Only bookmarks in this category (its slug).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Page size, 1 to 200. Default 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 200))]
    pub limit: Option<u32>,
    /// Number of results to skip, for paging. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

/// A page of bookmarks, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BookmarkPage {
    /// The bookmarks on this page.
    pub bookmarks: Vec<Bookmark>,
    /// How many bookmarks match in total.
    pub total: u64,
    /// The page size used.
    pub limit: u32,
    /// The offset used.
    pub offset: u32,
}

/// Input of `get_bookmark`: give `id` or `slug`, not both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GetBookmarkInput {
    /// The bookmark's numeric id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub id: Option<i64>,
    /// The bookmark's slug, for example `rust-book-1a2b3c4`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
}

/// Input of tools that take no arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// A category with the number of bookmarks in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    /// The category.
    #[serde(flatten)]
    pub category: Category,
    /// How many bookmarks it has.
    pub count: u64,
}

/// Every category, by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CategoryList {
    /// The categories, sorted by name.
    pub categories: Vec<CategoryCount>,
}

/// One file of an OKF bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OkfFile {
    /// Bundle-relative path, for example `japan/index.md`.
    pub path: String,
    /// The markdown text.
    pub content: String,
}

/// The whole board as an OKF v0.1 knowledge bundle: one markdown concept per
/// bookmark, a folder per category, `index.md` files and `log.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OkfBundle {
    /// When the bundle was made (ISO 8601, milliseconds).
    pub generated_at: String,
    /// The files, root `index.md` first.
    pub files: Vec<OkfFile>,
}

/// Where the saved title, description and category came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Enrichment {
    /// Where the title came from: `input`, `stored` (the URL was already
    /// saved), `metadata_api`, `youtube_oembed`, `page` or `domain` (the
    /// fallback when nothing else worked).
    pub title_source: String,
    /// Where the category came from: `input`, `stored`, `ai` or `fallback`
    /// (no AI provider, or it failed: category `other`).
    pub category_source: String,
    /// What did not work, in plain words. Enrichment failures never block a save.
    pub notes: Vec<String>,
}

/// Result of `save_bookmark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    /// The bookmark as stored.
    pub bookmark: Bookmark,
    /// True when the URL was new; false when an existing bookmark was updated.
    pub created: bool,
    /// How the missing fields were filled.
    pub enrichment: Enrichment,
}

/// Input of `update_bookmark`: the id plus the fields to change. A missing
/// field keeps its value; a `null` description clears it. Unknown fields are
/// refused (the fields are listed here, not flattened from
/// [`BookmarkPatch`], because serde cannot refuse unknown fields through
/// `flatten`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateBookmarkInput {
    /// The bookmark's numeric id.
    #[schemars(range(min = 1))]
    pub id: i64,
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

impl UpdateBookmarkInput {
    /// The changes as a `bookmarks-core` patch.
    #[must_use]
    pub fn patch(&self) -> BookmarkPatch {
        BookmarkPatch {
            title: self.title.clone(),
            description: self.description.clone(),
            category_slug: self.category_slug.clone(),
        }
    }
}

/// A present field (even `null`) becomes `Some(value)`; serde's `default`
/// gives `None` for a missing one.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

/// Input of tools that take a numeric id only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IdInput {
    /// The numeric id.
    #[schemars(range(min = 1))]
    pub id: i64,
}

/// Result of `delete_bookmark`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Deleted {
    /// The id of the deleted bookmark.
    pub id: i64,
    /// Always true.
    pub deleted: bool,
}

/// Input of `update_category`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCategoryInput {
    /// The category's numeric id.
    #[schemars(range(min = 1))]
    pub id: i64,
    /// New display name, 1 to 100 characters.
    #[schemars(length(min = 1, max = 100))]
    pub name: String,
    /// New URL slug, 1 to 50 characters of `a-z`, `0-9` and `-`.
    #[schemars(length(min = 1, max = 50), regex(pattern = r"^[a-z0-9-]+$"))]
    pub slug: String,
}

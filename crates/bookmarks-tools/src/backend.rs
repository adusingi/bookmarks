//! What runs the tools. The Worker implements [`Backend`] over D1; the CLI
//! (ticket 10) can implement it over the REST API. A tool without a backend
//! method does not compile, so the registry and the backends cannot drift.

use async_trait::async_trait;
use bookmarks_core::{Bookmark, Category, CategoryInput, NewBookmark};

use crate::error::ToolError;
use crate::types::{
    BookmarkPage, CategoryList, Deleted, GetBookmarkInput, IdInput, ListBookmarksInput, NoInput,
    OkfBundle, SaveResult, SearchBookmarksInput, UpdateBookmarkInput, UpdateCategoryInput,
};

/// One method per tool. Inputs arrive typed and parsed; a backend checks
/// the domain rules (`bookmarks-core` validation, existence, uniqueness).
/// Write methods run only after the caller proved owner auth.
///
/// Single-threaded like a Worker, so futures are not `Send`.
#[async_trait(?Send)]
pub trait Backend {
    /// `list_bookmarks`.
    async fn list_bookmarks(&self, input: ListBookmarksInput) -> Result<BookmarkPage, ToolError>;
    /// `search_bookmarks`.
    async fn search_bookmarks(
        &self,
        input: SearchBookmarksInput,
    ) -> Result<BookmarkPage, ToolError>;
    /// `get_bookmark`.
    async fn get_bookmark(&self, input: GetBookmarkInput) -> Result<Bookmark, ToolError>;
    /// `list_categories`.
    async fn list_categories(&self, input: NoInput) -> Result<CategoryList, ToolError>;
    /// `export_okf`.
    async fn export_okf(&self, input: NoInput) -> Result<OkfBundle, ToolError>;
    /// `save_bookmark`.
    async fn save_bookmark(&self, input: NewBookmark) -> Result<SaveResult, ToolError>;
    /// `update_bookmark`.
    async fn update_bookmark(&self, input: UpdateBookmarkInput) -> Result<Bookmark, ToolError>;
    /// `delete_bookmark`.
    async fn delete_bookmark(&self, input: IdInput) -> Result<Deleted, ToolError>;
    /// `create_category`.
    async fn create_category(&self, input: CategoryInput) -> Result<Category, ToolError>;
    /// `update_category`.
    async fn update_category(&self, input: UpdateCategoryInput) -> Result<Category, ToolError>;
}

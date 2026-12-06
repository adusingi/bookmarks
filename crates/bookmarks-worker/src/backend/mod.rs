//! [`bookmarks_tools::Backend`] over D1: what each tool does.
//!
//! Owner auth is checked before a write tool is called (`api.rs`), so the
//! methods here only enforce domain rules.

mod category;
mod read;
mod write;

use async_trait::async_trait;
use bookmarks_core::{Bookmark, Category, CategoryInput, NewBookmark};
use bookmarks_tools::{
    Backend, BookmarkPage, CategoryList, Deleted, GetBookmarkInput, IdInput, ListBookmarksInput,
    NoInput, OkfBundle, SaveResult, SearchBookmarksInput, ToolError, UpdateBookmarkInput,
    UpdateCategoryInput,
};

use crate::host::Host;
use crate::okf;

/// The tools, run against a [`Host`].
pub struct HostBackend<'a> {
    /// The platform.
    pub host: &'a dyn Host,
}

#[async_trait(?Send)]
impl Backend for HostBackend<'_> {
    async fn list_bookmarks(&self, input: ListBookmarksInput) -> Result<BookmarkPage, ToolError> {
        read::list(self.host, input).await
    }

    async fn search_bookmarks(
        &self,
        input: SearchBookmarksInput,
    ) -> Result<BookmarkPage, ToolError> {
        read::search(self.host, input).await
    }

    async fn get_bookmark(&self, input: GetBookmarkInput) -> Result<Bookmark, ToolError> {
        read::get(self.host, input).await
    }

    async fn list_categories(&self, _: NoInput) -> Result<CategoryList, ToolError> {
        read::categories(self.host).await
    }

    async fn export_okf(&self, _: NoInput) -> Result<OkfBundle, ToolError> {
        okf::bundle(self.host).await
    }

    async fn save_bookmark(&self, input: NewBookmark) -> Result<SaveResult, ToolError> {
        write::save(self.host, input).await
    }

    async fn update_bookmark(&self, input: UpdateBookmarkInput) -> Result<Bookmark, ToolError> {
        write::update(self.host, input).await
    }

    async fn delete_bookmark(&self, input: IdInput) -> Result<Deleted, ToolError> {
        write::delete(self.host, input).await
    }

    async fn create_category(&self, input: CategoryInput) -> Result<Category, ToolError> {
        category::create(self.host, input).await
    }

    async fn update_category(&self, input: UpdateCategoryInput) -> Result<Category, ToolError> {
        category::update(self.host, input).await
    }
}

//! The Bookmarks tool registry (map decision D7): every agent-facing tool is
//! defined once, here, and every interface is a view of it.
//!
//! - A tool is a type implementing [`Tool`]: name, agent-facing description,
//!   typed input and output (serde + `schemars`), scope (`public` or
//!   `write`), REST binding and effects.
//! - [`TOOLS`] erases them into [`ToolDef`] values. The REST router
//!   ([`rest::route`]) dispatches through it and the OpenAPI document
//!   ([`openapi()`]) is generated from it; UTCP, MCP, the A2A card,
//!   `llms.txt` ([`agents`], ticket 07) and the CLI (ticket 10) are further views.
//! - [`Backend`] runs the tools. It has one method per tool, so a new tool
//!   without an implementation does not compile.
//!
//! No Worker or HTTP types: the Worker, the CLI and tests all use this crate.

pub mod agents;
mod backend;
mod catalog;
mod def;
mod error;
mod extra;
mod openapi;
pub mod rest;
mod schema;
mod types;

pub use backend::Backend;
pub use catalog::{
    CreateCategory, DeleteBookmark, ExportOkf, GetBookmark, ListBookmarks, ListCategories,
    SaveBookmark, SearchBookmarks, UpdateBookmark, UpdateCategory,
};
pub use def::{
    Effects, Method, Param, ParamKind, Rest, RestInput, RestOutput, Scope, Tool, ToolDef,
    ToolFuture,
};
pub use error::{ErrorBody, ErrorKind, ToolError};
pub use extra::{EXTRA_ROUTES, ExtraRoute};
pub use openapi::openapi;
pub use schema::schema_settings;
pub use types::{
    BookmarkPage, CategoryCount, CategoryList, DEFAULT_LIMIT, Deleted, Enrichment,
    GetBookmarkInput, IdInput, ListBookmarksInput, MAX_LIMIT, MAX_QUERY_CHARS, NoInput, OkfBundle,
    OkfFile, SaveResult, SearchBookmarksInput, UpdateBookmarkInput, UpdateCategoryInput,
};

/// Every tool, in the order interfaces list them: reads, then writes.
pub static TOOLS: [ToolDef; 10] = [
    ToolDef::of::<ListBookmarks>(),
    ToolDef::of::<SearchBookmarks>(),
    ToolDef::of::<GetBookmark>(),
    ToolDef::of::<ListCategories>(),
    ToolDef::of::<ExportOkf>(),
    ToolDef::of::<SaveBookmark>(),
    ToolDef::of::<UpdateBookmark>(),
    ToolDef::of::<DeleteBookmark>(),
    ToolDef::of::<CreateCategory>(),
    ToolDef::of::<UpdateCategory>(),
];

/// The tool called `name`.
#[must_use]
pub fn tool(name: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| t.name == name)
}

//! Every tool example is a valid input, and bad input is a 400.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bookmarks_core::{Bookmark, Category, CategoryInput, CategoryRef, NewBookmark};
use bookmarks_tools::{
    Backend, BookmarkPage, CategoryList, Deleted, Enrichment, GetBookmarkInput, IdInput,
    ListBookmarksInput, NoInput, OkfBundle, SaveResult, SearchBookmarksInput, TOOLS, ToolError,
    UpdateBookmarkInput, UpdateCategoryInput, tool,
};
use serde_json::json;

/// A backend that echoes, to check that every example parses as its input.
struct Echo;

fn bookmark() -> Bookmark {
    Bookmark {
        id: 1,
        url: "https://example.com/".into(),
        title: "Example".into(),
        description: None,
        kind: "Link".into(),
        tags: vec!["other".into()],
        slug: "example-0123456".into(),
        created_at: "2026-01-01T00:00:00.000000Z".into(),
        category: CategoryRef {
            id: 12,
            name: "Other".into(),
            slug: "other".into(),
        },
    }
}

fn category() -> Category {
    Category {
        id: 1,
        name: "Other".into(),
        slug: "other".into(),
        seeded: true,
        created_at: "2026-01-01T00:00:00.000000Z".into(),
    }
}

fn page() -> BookmarkPage {
    BookmarkPage {
        bookmarks: vec![bookmark()],
        total: 1,
        limit: 50,
        offset: 0,
    }
}

#[async_trait::async_trait(?Send)]
impl Backend for Echo {
    async fn list_bookmarks(&self, _: ListBookmarksInput) -> Result<BookmarkPage, ToolError> {
        Ok(page())
    }
    async fn search_bookmarks(&self, _: SearchBookmarksInput) -> Result<BookmarkPage, ToolError> {
        Ok(page())
    }
    async fn get_bookmark(&self, _: GetBookmarkInput) -> Result<Bookmark, ToolError> {
        Ok(bookmark())
    }
    async fn list_categories(&self, _: NoInput) -> Result<CategoryList, ToolError> {
        Ok(CategoryList {
            categories: Vec::new(),
        })
    }
    async fn export_okf(&self, _: NoInput) -> Result<OkfBundle, ToolError> {
        Ok(OkfBundle {
            generated_at: String::new(),
            files: Vec::new(),
        })
    }
    async fn save_bookmark(&self, input: NewBookmark) -> Result<SaveResult, ToolError> {
        input.validate()?;
        Ok(SaveResult {
            bookmark: bookmark(),
            created: true,
            enrichment: Enrichment {
                title_source: "input".into(),
                category_source: "input".into(),
                notes: Vec::new(),
            },
        })
    }
    async fn update_bookmark(&self, input: UpdateBookmarkInput) -> Result<Bookmark, ToolError> {
        input.patch().validate()?;
        Ok(bookmark())
    }
    async fn delete_bookmark(&self, input: IdInput) -> Result<Deleted, ToolError> {
        Ok(Deleted {
            id: input.id,
            deleted: true,
        })
    }
    async fn create_category(&self, input: CategoryInput) -> Result<Category, ToolError> {
        input.validate()?;
        Ok(category())
    }
    async fn update_category(&self, _: UpdateCategoryInput) -> Result<Category, ToolError> {
        Ok(category())
    }
}

#[test]
fn examples_are_valid_inputs_and_bad_input_is_400() {
    for t in &TOOLS {
        let out = pollster::block_on(t.call(&Echo, t.example_input()));
        assert!(out.is_ok(), "{}: {out:?}", t.name);
    }
    let save = tool("save_bookmark").unwrap();
    let err = pollster::block_on(save.call(&Echo, json!({"url": "javascript:alert(1)"})));
    assert_eq!(err.unwrap_err().code, "unsupported_url_scheme");
    let list = tool("list_bookmarks").unwrap();
    let err = pollster::block_on(list.call(&Echo, json!({"nope": 1})));
    assert_eq!(err.unwrap_err().code, "invalid_request");
}

/// Every tool refuses unknown input fields (a typo must not be dropped
/// silently), on every interface: the schema says so and the parser does.
/// `update_bookmark` lists its fields instead of flattening a patch, since
/// serde cannot refuse unknown fields through `flatten`.
#[test]
fn inputs_refuse_unknown_fields() {
    for t in &TOOLS {
        let schema = t.input_schema().to_value();
        assert_eq!(schema["additionalProperties"], false, "{}", t.name);
        let mut input = t.example_input();
        input["surprise"] = json!(1);
        let err = pollster::block_on(t.call(&Echo, input)).unwrap_err();
        assert_eq!(err.code, "invalid_request", "{}", t.name);
        assert!(
            err.message.contains("surprise"),
            "{}: {}",
            t.name,
            err.message
        );
    }
    // `description: null` still clears; a missing one keeps.
    let parsed: UpdateBookmarkInput =
        serde_json::from_value(json!({"id": 1, "description": null})).unwrap();
    assert_eq!(parsed.patch().description, Some(None));
    let parsed: UpdateBookmarkInput = serde_json::from_value(json!({"id": 1})).unwrap();
    assert_eq!(parsed.patch().description, None);
}

//! Registry rules and the drift test (map decision D7): the OpenAPI document
//! has exactly one operation per tool, and the REST router reaches each one.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;

use bookmarks_core::{Bookmark, Category, CategoryInput, CategoryRef, NewBookmark};
use bookmarks_tools::rest::{Route, build_input, route};
use bookmarks_tools::{
    Backend, BookmarkPage, CategoryList, Deleted, Enrichment, GetBookmarkInput, IdInput,
    ListBookmarksInput, NoInput, OkfBundle, RestInput, SaveResult, Scope, SearchBookmarksInput,
    TOOLS, ToolError, UpdateBookmarkInput, UpdateCategoryInput, openapi, tool,
};
use serde_json::{Value, json};

#[test]
fn names_are_unique_and_well_formed() {
    let names: BTreeSet<_> = TOOLS.iter().map(|t| t.name).collect();
    assert_eq!(names.len(), TOOLS.len());
    let want: BTreeSet<_> = [
        "list_bookmarks",
        "search_bookmarks",
        "get_bookmark",
        "list_categories",
        "export_okf",
        "save_bookmark",
        "update_bookmark",
        "delete_bookmark",
        "create_category",
        "update_category",
    ]
    .into();
    assert_eq!(names, want, "the map's tool table");
    for t in &TOOLS {
        assert!(t.name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
        assert!(t.rest.path.starts_with("/api/v1/"), "{}", t.rest.path);
        assert!(
            t.description.len() > 120,
            "{} needs a real description",
            t.name
        );
        assert!(!t.tags.is_empty());
        assert_eq!(tool(t.name).map(|d| d.name), Some(t.name));
        // Writes need owner auth, reads change nothing.
        assert_eq!(t.scope == Scope::Write, !t.effects.read_only, "{}", t.name);
        if t.scope == Scope::Write {
            assert!(t.description.contains("owner auth"), "{}", t.name);
        }
    }
}

#[test]
fn drift_openapi_paths_equal_registry_tools() {
    let doc = openapi("https://bookmarks.example");
    let mut documented = BTreeSet::new();
    for (path, item) in doc["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            documented.insert((
                method.to_ascii_uppercase(),
                path.clone(),
                op["operationId"].as_str().unwrap().to_owned(),
            ));
        }
    }
    let registry: BTreeSet<_> = TOOLS
        .iter()
        .map(|t| {
            (
                t.rest.method.as_str().to_owned(),
                t.rest.path.to_owned(),
                t.name.to_owned(),
            )
        })
        .collect();
    assert_eq!(documented, registry);
    assert_eq!(doc["openapi"], "3.1.0");
    // Every write operation asks for the owner's token; reads do not.
    for t in &TOOLS {
        let op = &doc["paths"][t.rest.path][t.rest.method.as_str().to_ascii_lowercase()];
        assert_eq!(
            op["security"].is_array(),
            t.scope == Scope::Write,
            "{}",
            t.name
        );
        if let Some(body) = op.pointer("/requestBody/content/application~1json/schema") {
            let text = body.to_string();
            assert!(
                !text.contains("$defs"),
                "{}: body schema must be flat",
                t.name
            );
            for p in t.rest.path_params {
                assert!(body["properties"].get(p.name).is_none(), "{}", t.name);
            }
        }
    }
    // Every $ref resolves inside the document.
    let text = doc.to_string();
    for (i, _) in text.match_indices("\"$ref\":\"#/") {
        let rest = &text[i + 9..];
        let pointer = &rest[..rest.find('"').unwrap()];
        assert!(doc.pointer(pointer).is_some(), "dangling {pointer}");
    }
}

#[test]
fn the_router_reaches_every_tool_with_its_example() {
    for t in &TOOLS {
        let example = t.example_input();
        let id = example
            .get("id")
            .map_or_else(|| "42".to_owned(), Value::to_string);
        let concrete = t.rest.path.replace("{id}", &id);
        let Route::Tool(found, params) = route(t.rest.method.as_str(), &concrete) else {
            panic!("{} not routed", t.name);
        };
        assert_eq!(found.name, t.name);
        let query: Vec<(String, String)> = match t.rest.input {
            RestInput::Query(ps) => ps
                .iter()
                .filter_map(|p| example.get(p.name).map(|v| (p.name.to_owned(), unquote(v))))
                .collect(),
            RestInput::JsonBody => Vec::new(),
        };
        let mut body = example.clone();
        if let Some(obj) = body.as_object_mut() {
            obj.remove("id");
        }
        let input = build_input(found, &params, &query, body.to_string().as_bytes()).unwrap();
        assert_eq!(input, example, "{}", t.name);
    }
    assert!(
        matches!(route("PUT", "/api/v1/bookmarks"), Route::MethodNotAllowed(m) if m.len() == 2)
    );
    assert!(matches!(route("GET", "/api/v1/nope"), Route::NotFound));
    assert!(matches!(
        route("GET", "/api/v1/bookmarks/"),
        Route::NotFound
    ));
}

fn unquote(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

#[test]
fn path_and_query_mapping() {
    let Route::Tool(t, params) = route("GET", "/api/v1/bookmarks/rust-book-1a2b3c4") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], b"").unwrap(),
        json!({"slug": "rust-book-1a2b3c4"})
    );
    let Route::Tool(t, params) = route("GET", "/api/v1/bookmarks/%E6%97%A5-1a2b3c4") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], b"").unwrap(),
        json!({"slug": "日-1a2b3c4"})
    );
    let Route::Tool(t, _) = route("GET", "/api/v1/bookmarks") else {
        panic!()
    };
    let bad = [("limit".to_owned(), "ten".to_owned())];
    assert_eq!(
        build_input(t, &[], &bad, b"").unwrap_err().code,
        "invalid_request"
    );
    let Route::Tool(t, params) = route("PATCH", "/api/v1/bookmarks/7") else {
        panic!()
    };
    let err = build_input(t, &params, &[], br#"{"id":8}"#).unwrap_err();
    assert_eq!(err.code, "invalid_request");
    assert_eq!(
        build_input(t, &params, &[], b"[1]").unwrap_err().code,
        "invalid_json"
    );
    let Route::Tool(t, _) = route("GET", "/api/v1/search") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &[], &[], b"").unwrap_err().code,
        "invalid_request"
    );
}

#[test]
fn schemas_are_self_contained_objects() {
    for t in &TOOLS {
        for schema in [t.input_schema(), t.output_schema()] {
            let v = serde_json::to_value(schema).unwrap();
            assert_eq!(v["type"], "object", "{}", t.name);
            let text = v.to_string();
            assert!(!text.contains("#/components"), "{}", t.name);
            assert!(
                !text.contains("\"int64\"") && !text.contains("\"uint32\""),
                "{}",
                t.name
            );
        }
    }
}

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
        input.patch.validate()?;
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

//! Registry rules and the drift test (map decision D7): the OpenAPI document
//! has exactly one operation per tool, and the REST router reaches each one.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;

use bookmarks_tools::rest::{Route, build_input, route};
use bookmarks_tools::{EXTRA_ROUTES, RestInput, Scope, TOOLS, openapi, tool};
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
    let mut registry: BTreeSet<_> = TOOLS
        .iter()
        .map(|t| {
            (
                t.rest.method.as_str().to_owned(),
                t.rest.path.to_owned(),
                t.name.to_owned(),
            )
        })
        .collect();
    // The allow-list of documented non-tool routes.
    registry.extend(EXTRA_ROUTES.iter().map(|r| {
        (
            r.method.to_owned(),
            r.path.to_owned(),
            r.operation_id.to_owned(),
        )
    }));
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

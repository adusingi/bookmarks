//! Arguments → HTTP request, for every command (no network).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bookmarks_cli::plan;
use bookmarks_cli::request::ApiRequest;
use serde_json::{Value, json};

const S: &str = "https://bookmarks.example";

fn one(argv: &[&str]) -> ApiRequest {
    let mut reqs = plan(argv).unwrap_or_else(|e| panic!("{argv:?}: {e:?}"));
    assert_eq!(reqs.len(), 1, "{argv:?}");
    reqs.remove(0)
}

/// (method, url, body)
fn shape(req: &ApiRequest) -> (&'static str, String, Option<Value>) {
    (req.method.as_str(), req.url(S), req.body.clone())
}

#[test]
fn reads_map_to_get_routes() {
    let r = one(&["bookmarks", "list"]);
    assert_eq!(shape(&r), ("GET", format!("{S}/api/v1/bookmarks"), None));
    assert!(!r.write);
    let r = one(&[
        "bookmarks",
        "list",
        "--category",
        "technology",
        "--limit",
        "20",
        "--offset",
        "40",
    ]);
    assert_eq!(
        r.url(S),
        format!("{S}/api/v1/bookmarks?category=technology&limit=20&offset=40")
    );
    let r = one(&["bookmarks", "search", "rust book", "--limit", "5"]);
    assert_eq!(r.url(S), format!("{S}/api/v1/search?q=rust%20book&limit=5"));
    let r = one(&["bookmarks", "search", "東京"]);
    assert_eq!(r.url(S), format!("{S}/api/v1/search?q=%E6%9D%B1%E4%BA%AC"));
    assert_eq!(
        one(&["bookmarks", "get", "42"]).url(S),
        format!("{S}/api/v1/bookmarks/42")
    );
    assert_eq!(
        one(&["bookmarks", "get", "rust-the-book-f4441b1"]).url(S),
        format!("{S}/api/v1/bookmarks/rust-the-book-f4441b1")
    );
    assert_eq!(
        one(&["bookmarks", "get", "a/b"]).path,
        "/api/v1/bookmarks/a%2Fb",
        "a slash cannot change the route"
    );
    assert_eq!(
        one(&["bookmarks", "categories", "list"]).url(S),
        format!("{S}/api/v1/categories")
    );
    let r = one(&["bookmarks", "export", "okf", "./out"]);
    assert_eq!(r.url(S), format!("{S}/api/v1/export/okf"));
    assert!(r.zip && !r.write);
}

#[test]
fn writes_map_to_json_bodies() {
    let r = one(&["bookmarks", "save", "https://example.com/"]);
    assert_eq!(
        shape(&r),
        (
            "POST",
            format!("{S}/api/v1/bookmarks"),
            Some(json!({"url": "https://example.com/"}))
        )
    );
    assert!(r.write);
    let r = one(&[
        "bookmarks",
        "save",
        "https://example.com/",
        "--title",
        "Ex",
        "--category",
        "japan",
        "--description",
        "D",
    ]);
    assert_eq!(
        r.body,
        Some(
            json!({"url": "https://example.com/", "title": "Ex", "categorySlug": "japan", "description": "D"})
        )
    );
    // The schema name works too.
    let r = one(&[
        "bookmarks",
        "save",
        "https://example.com/",
        "--category-slug",
        "japan",
    ]);
    assert_eq!(r.body.unwrap()["categorySlug"], "japan");

    let r = one(&[
        "bookmarks",
        "update",
        "42",
        "--title",
        "T",
        "--category",
        "tools",
    ]);
    assert_eq!(
        shape(&r),
        (
            "PATCH",
            format!("{S}/api/v1/bookmarks/42"),
            Some(json!({"title": "T", "categorySlug": "tools"}))
        )
    );
    let r = one(&["bookmarks", "update", "42", "--clear-description"]);
    assert_eq!(r.body, Some(json!({"description": null})));
    let r = one(&["bookmarks", "delete", "42", "--yes"]);
    assert_eq!(
        shape(&r),
        ("DELETE", format!("{S}/api/v1/bookmarks/42"), None)
    );
    assert!(r.write);

    let r = one(&[
        "bookmarks",
        "categories",
        "create",
        "Music & Sound",
        "--slug",
        "music",
    ]);
    assert_eq!(
        shape(&r),
        (
            "POST",
            format!("{S}/api/v1/categories"),
            Some(json!({"name": "Music & Sound", "slug": "music"}))
        )
    );
    let r = one(&[
        "bookmarks",
        "categories",
        "update",
        "12",
        "--name",
        "Misc",
        "--slug",
        "misc",
    ]);
    assert_eq!(
        shape(&r),
        (
            "PATCH",
            format!("{S}/api/v1/categories/12"),
            Some(json!({"name": "Misc", "slug": "misc"}))
        )
    );
}

#[test]
fn save_takes_many_urls() {
    let reqs = plan(&[
        "bookmarks",
        "save",
        "https://a.example/",
        "https://b.example/",
    ])
    .unwrap();
    let urls: Vec<&Value> = reqs
        .iter()
        .map(|r| &r.body.as_ref().unwrap()["url"])
        .collect();
    assert_eq!(
        urls,
        [&json!("https://a.example/"), &json!("https://b.example/")]
    );
}

#[test]
fn bad_command_lines_are_usage_errors() {
    for argv in [
        &["bookmarks", "get"][..],
        &["bookmarks", "list", "--limit", "ten"],
        &["bookmarks", "update", "x", "--title", "T"],
        &[
            "bookmarks",
            "update",
            "1",
            "--description",
            "D",
            "--clear-description",
        ],
        &["bookmarks", "categories", "create", "Music"],
        &["bookmarks", "nope"],
        &["bookmarks", "status"],
    ] {
        let err = plan(argv).unwrap_err();
        assert_eq!(
            (err.code.as_str(), err.exit),
            ("usage_error", 2),
            "{argv:?}"
        );
    }
}

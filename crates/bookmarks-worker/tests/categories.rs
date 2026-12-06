//! `/api/v1/categories`: list with counts, create and rename.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{TestHost, json};
use serde_json::json;

#[test]
fn categories_list_with_counts() {
    let host = TestHost::with_fixture_data();
    let body = json(&host.call("GET", "/api/v1/categories"));
    let cats = body["data"]["categories"].as_array().unwrap();
    assert_eq!(cats.len(), 14);
    let other = cats.iter().find(|c| c["slug"] == "other").unwrap();
    assert_eq!(other["count"], 3);
}

#[test]
fn category_writes() {
    let host = TestHost::with_fixture_data();
    let res = host.write(
        "POST",
        "/api/v1/categories",
        &json!({ "name": "Music", "slug": "music" }),
    );
    assert_eq!(res.status, 200);
    let created = json(&res);
    assert_eq!(created["data"]["id"], 15);
    assert_eq!(created["data"]["seeded"], false);
    let clash = host.write(
        "POST",
        "/api/v1/categories",
        &json!({ "name": "music", "slug": "music" }),
    );
    assert_eq!(clash.status, 409);
    let bad = host.write(
        "POST",
        "/api/v1/categories",
        &json!({ "name": "X", "slug": "Bad Slug" }),
    );
    assert_eq!(bad.status, 400);
    let renamed = host.write(
        "PATCH",
        "/api/v1/categories/15",
        &json!({ "name": "Music & Sound", "slug": "music" }),
    );
    assert_eq!(json(&renamed)["data"]["name"], "Music & Sound");
    assert_eq!(
        host.write(
            "PATCH",
            "/api/v1/categories/999",
            &json!({ "name": "A", "slug": "a" })
        )
        .status,
        404
    );
}

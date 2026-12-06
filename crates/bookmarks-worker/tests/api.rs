//! `/api/v1`: envelope, auth, CORS, status codes, search and every route.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{TestHost, json, request};
use serde_json::json;

#[test]
fn list_and_get_are_public_with_open_cors() {
    let host = TestHost::with_fixture_data();
    let res = host.call("GET", "/api/v1/bookmarks?limit=2");
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
    let body = json(&res);
    assert_eq!(body["success"], true);
    let page = &body["data"];
    assert_eq!(page["total"], 10);
    assert_eq!(page["limit"], 2);
    // Newest first, with microseconds kept.
    assert_eq!(page["bookmarks"][0]["id"], 9);
    assert_eq!(
        page["bookmarks"][0]["createdAt"],
        "2026-03-07T07:07:07.070707Z"
    );
    assert_eq!(page["bookmarks"][0]["category"]["slug"], "cooking");

    let one = json(&host.call("GET", "/api/v1/bookmarks/4"));
    assert_eq!(one["data"]["tags"][2], "with \"quote\"");
    let by_slug = json(&host.call("GET", "/api/v1/bookmarks/rust-the-book-f4441b1"));
    assert_eq!(by_slug["data"]["id"], 4);

    let missing = host.call("GET", "/api/v1/bookmarks/999");
    assert_eq!(missing.status, 404);
    assert_eq!(json(&missing)["error"]["code"], "not_found");
    assert_eq!(
        missing.header_value("access-control-allow-origin"),
        Some("*")
    );
}

#[test]
fn list_filters_and_validates() {
    let host = TestHost::with_fixture_data();
    let japan = json(&host.call("GET", "/api/v1/bookmarks?category=japan"));
    assert_eq!(japan["data"]["total"], 1);
    let nope = host.call("GET", "/api/v1/bookmarks?category=nope");
    assert_eq!(nope.status, 404);
    assert_eq!(json(&nope)["error"]["code"], "category_not_found");
    for bad in ["limit=0", "limit=201", "limit=x", "offset=-1"] {
        let res = host.call("GET", &format!("/api/v1/bookmarks?{bad}"));
        assert_eq!(res.status, 400, "{bad}");
        assert_eq!(json(&res)["success"], false);
    }
}

fn search_ids(host: &TestHost, q: &str) -> Vec<i64> {
    let res = host.call("GET", &format!("/api/v1/search?q={q}"));
    assert_eq!(res.status, 200, "{q}");
    json(&res)["data"]["bookmarks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_i64().unwrap())
        .collect()
}

#[test]
fn search_handles_japanese_accents_and_case() {
    let host = TestHost::with_fixture_data();
    assert_eq!(search_ids(&host, "%E6%9D%B1%E4%BA%AC"), [1]); // 東京
    assert_eq!(search_ids(&host, "%E5%A4%A9"), [1]); // 天: one kanji
    assert_eq!(search_ids(&host, "%E3%83%A9%E3%83%BC"), [9]); // ラー
    assert_eq!(search_ids(&host, "caf%C3%A9"), [2]);
    assert_eq!(search_ids(&host, "CAF%C3%89"), [2]);
    assert_eq!(search_ids(&host, "montr%C3%A9al"), [2]); // description
    assert_eq!(search_ids(&host, "%C3%BCber"), [7]);
    assert_eq!(search_ids(&host, "D1"), [3]);
    // NFKC: full-width letters match ASCII.
    assert_eq!(search_ids(&host, "fullwidth"), [6]);
    // % and _ are plain characters, not wildcards.
    assert_eq!(search_ids(&host, "100%25"), [9]);
    assert_eq!(search_ids(&host, "homemade_style"), [9]);
    assert!(search_ids(&host, "0%25h").is_empty());
    assert!(search_ids(&host, "zzzz").is_empty());
    let scoped = json(&host.call("GET", "/api/v1/search?q=rust&category=japan"));
    assert_eq!(scoped["data"]["total"], 0);
    assert_eq!(host.call("GET", "/api/v1/search?q=").status, 400);
}

#[test]
fn writes_need_the_owner_token() {
    let host = TestHost::with_fixture_data();
    let body = json!({ "url": "https://example.com/x", "title": "X", "categorySlug": "tools" });
    let mut req = request("POST", "/api/v1/bookmarks");
    req.body = serde_json::to_vec(&body).unwrap();
    let res = host.send(&req);
    assert_eq!(res.status, 401);
    assert_eq!(res.header_value("www-authenticate"), Some("Bearer"));
    assert_eq!(res.header_value("access-control-allow-origin"), None);
    let wrong = host.send(
        &req.clone()
            .with_header("authorization", "Bearer wrong-token-0123456789"),
    );
    assert_eq!(wrong.status, 401);

    // No DEV_OWNER_TOKEN: every write is refused, even with a token.
    host.set_var("DEV_OWNER_TOKEN", "");
    let res = host.write("POST", "/api/v1/bookmarks", &body);
    assert_eq!(res.status, 401);
    assert!(
        json(&res)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no owner credential")
    );
    // A short token is refused too.
    host.set_var("DEV_OWNER_TOKEN", "short");
    assert_eq!(host.write("POST", "/api/v1/bookmarks", &body).status, 401);
}

#[test]
fn bookmark_write_lifecycle() {
    let host = TestHost::with_fixture_data();
    let body =
        json!({ "url": "https://example.com/x", "title": "Café X", "categorySlug": "tools" });
    let res = host.write("POST", "/api/v1/bookmarks", &body);
    assert_eq!(res.status, 201);
    assert_eq!(res.header_value("access-control-allow-origin"), None);
    let saved = json(&res);
    let id = saved["data"]["bookmark"]["id"].as_i64().unwrap();
    assert_eq!(id, 12, "after the old sequence (11)");
    assert_eq!(saved["data"]["created"], true);
    assert_eq!(
        saved["data"]["bookmark"]["createdAt"],
        "2026-12-06T01:02:03.456000Z"
    );
    assert!(
        host.fetched_urls().is_empty(),
        "title and category sent: no fetch"
    );

    // The same URL again: an update of the sent fields, 200.
    let again = host.write(
        "POST",
        "/api/v1/bookmarks",
        &json!({ "url": "https://example.com/x", "description": "d" }),
    );
    assert_eq!(again.status, 200);
    let again = json(&again);
    assert_eq!(again["data"]["created"], false);
    assert_eq!(again["data"]["bookmark"]["title"], "Café X");
    assert_eq!(again["data"]["bookmark"]["description"], "d");

    let patched = host.write(
        "PATCH",
        &format!("/api/v1/bookmarks/{id}"),
        &json!({ "title": "Zebra crossing", "categorySlug": "japan" }),
    );
    assert_eq!(patched.status, 200);
    let patched = json(&patched);
    assert_eq!(patched["data"]["category"]["slug"], "japan");
    assert_eq!(search_ids(&host, "zebra"), [id]);

    assert_eq!(
        host.write("PATCH", &format!("/api/v1/bookmarks/{id}"), &json!({}))
            .status,
        400
    );
    assert_eq!(
        host.write(
            "PATCH",
            &format!("/api/v1/bookmarks/{id}"),
            &json!({ "id": 1, "title": "t" })
        )
        .status,
        400
    );
    assert_eq!(
        host.write(
            "PATCH",
            &format!("/api/v1/bookmarks/{id}"),
            &json!({ "categorySlug": "nope" })
        )
        .status,
        404
    );

    let gone = json(&host.write("DELETE", &format!("/api/v1/bookmarks/{id}"), &json!(null)));
    assert_eq!(gone["data"], json!({ "id": id, "deleted": true }));
    assert_eq!(
        host.write("DELETE", &format!("/api/v1/bookmarks/{id}"), &json!(null))
            .status,
        404
    );
}

#[test]
fn legacy_rows_can_be_read_and_deleted() {
    let host = TestHost::with_fixture_data();
    // Row 5 is a mailto: URL, kept by the import.
    assert_eq!(host.call("GET", "/api/v1/bookmarks/5").status, 200);
    let res = host.write("DELETE", "/api/v1/bookmarks/5", &json!(null));
    assert_eq!(res.status, 200);
}

#[test]
fn protocol_errors() {
    let host = TestHost::with_fixture_data();
    let res = host.call("PUT", "/api/v1/bookmarks");
    assert_eq!(res.status, 405);
    assert_eq!(res.header_value("allow"), Some("GET, POST"));
    assert_eq!(host.call("GET", "/api/v1/nope").status, 404);

    let mut req = request("POST", "/api/v1/bookmarks")
        .with_header("authorization", &format!("Bearer {}", common::TOKEN));
    req.body = b"{not json".to_vec();
    let res = host.send(&req);
    assert_eq!(res.status, 400);
    assert_eq!(json(&res)["error"]["code"], "invalid_json");
    req.body = vec![b' '; 64 * 1024 + 1];
    assert_eq!(host.send(&req).status, 413);

    host.allow.set(false);
    let res = host.call("GET", "/api/v1/bookmarks");
    assert_eq!(res.status, 429);
    assert_eq!(res.header_value("retry-after"), Some("60"));
    assert_eq!(json(&res)["error"]["code"], "rate_limited");
}

#[test]
fn preflight_and_openapi() {
    let host = TestHost::new();
    let pre = host.call("OPTIONS", "/api/v1/bookmarks");
    assert_eq!(pre.status, 204);
    assert_eq!(
        pre.header_value("access-control-allow-methods"),
        Some("GET, OPTIONS")
    );
    assert_eq!(pre.header_value("access-control-allow-origin"), Some("*"));

    let res = host.call("GET", "/api/v1/openapi.json");
    assert_eq!(res.status, 200);
    let doc = json(&res);
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["servers"][0]["url"], "https://bookmarks.test");
    assert!(doc["paths"]["/api/v1/bookmarks"]["post"].is_object());
}

#[test]
fn unknown_paths_are_plain_404() {
    let host = TestHost::new();
    let res = host.call("GET", "/nowhere");
    assert_eq!(res.status, 404);
    assert!(
        res.header_value("content-type")
            .unwrap()
            .starts_with("text/plain")
    );
}

//! The legacy API answers byte for byte like the Next.js routes did
//! (fixtures/legacy-api.json, recorded from the Next.js routes for the same
//! rows and upstream answers; frozen since ticket 03 removed Next.js).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::host::HostError;
use common::{TestHost, json, read, request};
use serde_json::Value;

#[test]
fn legacy_routes_match_the_nextjs_fixtures() {
    let fixture: Value = serde_json::from_str(&read("fixtures/legacy-api.json")).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() >= 30);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let host = TestHost::with_fixture_data();
        if let Some(env) = case["env"].as_object() {
            for (k, v) in env {
                host.set_var(k, v.as_str().unwrap());
            }
        }
        if let Some(upstream) = case["upstream"].as_object() {
            for (url, answer) in upstream {
                if answer == "throw" {
                    host.fail(url, HostError::Upstream);
                } else {
                    let status = u16::try_from(answer["status"].as_u64().unwrap()).unwrap();
                    host.answer(url, status, answer["body"].as_str().unwrap());
                }
            }
        }
        let res = host.call("GET", case["path"].as_str().unwrap());
        let want = &case["response"];
        assert_eq!(
            String::from_utf8(res.body.clone()).unwrap(),
            want["body"].as_str().unwrap(),
            "{name}: body"
        );
        assert_eq!(
            u64::from(res.status),
            want["status"].as_u64().unwrap(),
            "{name}: status"
        );
        assert_eq!(
            res.header_value("content-type"),
            want["contentType"].as_str(),
            "{name}: content-type"
        );
        assert_eq!(
            res.header_value("cache-control"),
            want["cacheControl"].as_str(),
            "{name}: cache-control"
        );
        let fetched: Vec<String> = case["fetched"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u.as_str().unwrap().to_owned())
            .collect();
        let mut got = host.fetched_urls();
        let mut want_urls = fetched.clone();
        got.sort();
        want_urls.sort();
        assert_eq!(got, want_urls, "{name}: upstream URLs");
    }
}

#[test]
fn old_writes_are_gone_with_a_pointer() {
    let host = TestHost::with_fixture_data();
    for (method, path) in [
        ("POST", "/api/resources"),
        ("PATCH", "/api/resources/3"),
        ("DELETE", "/api/resources/3"),
        ("POST", "/api/categories"),
        ("PATCH", "/api/categories/2"),
        ("POST", "/api/admin/login"),
        ("POST", "/api/admin/logout"),
    ] {
        let res = host.call(method, path);
        assert_eq!(res.status, 410, "{method} {path}");
        let body = json(&res);
        assert_eq!(body["success"], false);
        assert!(
            body["error"].as_str().unwrap().contains("/api/v1"),
            "{body}"
        );
        assert!(
            res.header_value("link")
                .unwrap()
                .contains("/api/v1/openapi.json")
        );
    }
    // Nothing changed.
    let n: i64 = host
        .db
        .query_row("SELECT count(*) FROM resources", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 10);
}

#[test]
fn legacy_api_is_rate_limited() {
    let host = TestHost::with_fixture_data();
    host.allow.set(false);
    let res =
        host.send(&request("GET", "/api/resources").with_header("cf-connecting-ip", "203.0.113.9"));
    assert_eq!(res.status, 429);
    assert_eq!(res.header_value("retry-after"), Some("60"));
    assert_eq!(json(&res)["success"], false);
}

#[test]
fn legacy_garbage_paging_is_a_400_not_a_500() {
    let host = TestHost::with_fixture_data();
    let res = host.call("GET", "/api/resources?limit=abc");
    assert_eq!(res.status, 400);
    assert_eq!(json(&res)["success"], false);
}

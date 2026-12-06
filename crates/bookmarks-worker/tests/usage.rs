//! Usage metrics (ticket 09) through the router: one data point per API
//! call, its shape, and no personal data in it. Also the MCP Registry proof
//! route.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_worker::usage::{DataPoint, SURFACE_HEADER, Surface};
use common::mcp::{bearer, call};
use common::{TestHost, request};
use serde_json::json;

const PRIVATE_URL: &str = "https://private.example/diary?who=alice";
const PRIVATE_TITLE: &str = "Alice's medical notes";
const IP: &str = "203.0.113.77";
const AGENT: &str = "Mozilla/5.0 (Secret Browser 1.0)";

fn points(host: &TestHost) -> Vec<DataPoint> {
    host.usage.borrow().clone()
}

/// Every word stored, for the "no personal data" checks.
fn stored_text(points: &[DataPoint]) -> String {
    points
        .iter()
        .flat_map(|p| std::iter::once(p.index).chain(p.blobs))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn a_rest_save_writes_one_point_without_personal_data() {
    let host = TestHost::new();
    let mut req = request("POST", "/api/v1/bookmarks?utm=secret-campaign")
        .with_header("authorization", &format!("Bearer {}", host.token))
        .with_header("content-type", "application/json")
        .with_header("cf-connecting-ip", IP)
        .with_header("user-agent", AGENT)
        .with_header(SURFACE_HEADER, "shortcut");
    req.body = json!({ "url": PRIVATE_URL, "title": PRIVATE_TITLE })
        .to_string()
        .into_bytes();
    let res = host.send(&req);
    assert_eq!(res.status, 201);

    let pts = points(&host);
    assert_eq!(pts.len(), 1);
    let p = pts[0];
    assert_eq!(p.index, "shortcut");
    assert_eq!(p.blobs, ["shortcut", "save_bookmark", "ok"]);
    assert_eq!(p.doubles[0], 201.0);
    assert!(p.doubles[1] >= 0.0);

    let text = stored_text(&pts);
    for secret in [
        PRIVATE_URL,
        "private.example",
        "alice",
        PRIVATE_TITLE,
        "medical",
        IP,
        AGENT,
        "Secret",
        "secret-campaign",
        &host.token,
        "bkm_",
    ] {
        assert!(!text.contains(secret), "{secret} leaked into {text}");
    }
}

#[test]
fn each_surface_is_counted_once_and_pages_are_not() {
    let host = TestHost::new();
    host.send(&request("GET", "/api/v1/bookmarks"));
    host.send(&request("GET", "/api/v1/bookmarks").with_header(SURFACE_HEADER, "cli"));
    host.send(&request("GET", "/api/v1/categories").with_header(SURFACE_HEADER, "utcp"));
    host.send(&request("OPTIONS", "/api/v1/bookmarks"));
    host.send(&request("GET", "/"));
    host.send(&request("GET", "/agents"));
    host.send(&request("GET", "/login"));
    host.send(&request("GET", "/llms.txt"));
    let got: Vec<_> = points(&host)
        .iter()
        .map(|p| (p.blobs[0], p.blobs[1], p.doubles[0]))
        .collect();
    assert_eq!(
        got,
        [
            ("rest", "list_bookmarks", 200.0),
            ("cli", "list_bookmarks", 200.0),
            ("utcp", "list_categories", 200.0),
            ("discovery", "llms_txt", 200.0),
        ]
    );
}

#[test]
fn errors_and_rate_limits_are_counted_as_errors() {
    let host = TestHost::new();
    // A write without a token.
    let mut req =
        request("POST", "/api/v1/bookmarks").with_header("content-type", "application/json");
    req.body = br#"{"url":"https://example.com/"}"#.to_vec();
    assert_eq!(host.send(&req).status, 401);
    host.allow.set(false);
    assert_eq!(host.send(&request("GET", "/api/v1/bookmarks")).status, 429);
    let got: Vec<_> = points(&host)
        .iter()
        .map(|p| (p.blobs[1], p.blobs[2], p.doubles[0]))
        .collect();
    assert_eq!(
        got,
        [
            ("save_bookmark", "error", 401.0),
            ("list_bookmarks", "error", 429.0)
        ]
    );
}

#[test]
fn mcp_calls_name_the_registry_tool() {
    let host = TestHost::new();
    let search = call("search_bookmarks", json!({ "q": "alice diary" }));
    assert_eq!(host.send(&search).status, 200);
    // A write tool with a valid token but bad input: a tool error (isError).
    let bad = bearer(
        call("save_bookmark", json!({ "url": "ftp://x" })),
        &host.token,
    );
    assert_eq!(host.send(&bad).status, 200);
    let unknown = call("alice_secret_tool", json!({}));
    host.send(&unknown);
    let pts = points(&host);
    let got: Vec<_> = pts
        .iter()
        .map(|p| (p.blobs[0], p.blobs[1], p.blobs[2]))
        .collect();
    assert_eq!(
        got,
        [
            ("mcp", "search_bookmarks", "ok"),
            ("mcp", "save_bookmark", "error"),
            ("mcp", "unknown", "error"),
        ]
    );
    assert!(!stored_text(&pts).contains("alice"));
}

#[test]
fn every_stored_word_is_from_the_closed_lists() {
    let host = TestHost::new();
    host.send(&request("GET", "/api/v1/bookmarks").with_header(SURFACE_HEADER, PRIVATE_URL));
    host.send(&request("GET", "/api/weather?lat=35.6&lon=139.7").with_header(SURFACE_HEADER, "ui"));
    host.send(&request("GET", "/api/location?type=search&query=alice"));
    host.send(&request(
        "GET",
        "/save?url=https%3A%2F%2Fprivate.example%2F",
    ));
    let surfaces: Vec<&str> = Surface::ALL.iter().map(|s| s.as_str()).collect();
    for p in points(&host) {
        assert!(surfaces.contains(&p.blobs[0]), "{p:?}");
        assert!(["ok", "error"].contains(&p.blobs[2]), "{p:?}");
        assert_eq!(p.index, p.blobs[0]);
    }
    let text = stored_text(&points(&host));
    assert!(!text.contains("private") && !text.contains("alice") && !text.contains("35.6"));
    let got: Vec<_> = points(&host)
        .iter()
        .map(|p| (p.blobs[0], p.blobs[1]))
        .collect();
    assert_eq!(
        got,
        [
            ("rest", "list_bookmarks"),
            ("ui", "weather"),
            ("legacy", "location"),
            ("bookmarklet", "save_form"),
        ]
    );
}

#[test]
fn registry_proof_is_served_only_when_set() {
    let host = TestHost::new();
    let path = "/.well-known/mcp-registry-auth";
    let res = host.call("GET", path);
    assert_eq!(res.status, 404);
    host.set_var("MCP_REGISTRY_AUTH", "  ");
    assert_eq!(host.call("GET", path).status, 404);

    let line = "v=MCPv1; k=ed25519; p=MCowBQYDK2VwAyEAexample";
    host.set_var("MCP_REGISTRY_AUTH", &format!("{line}\n"));
    let res = host.call("GET", path);
    assert_eq!(res.status, 200);
    assert_eq!(
        res.header_value("content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(res.body, format!("{line}\n").into_bytes());
    assert_eq!(host.call("POST", path).status, 405);
    assert!(
        points(&host).is_empty(),
        "the proof route is not an API call"
    );
}

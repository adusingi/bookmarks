//! `/mcp` auth: public tools without a token, write tools with a personal
//! access token or an OAuth token for `<origin>/mcp`, and the 401/403
//! challenges that start OAuth.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_worker::auth::AccessScope;
use common::mcp::{bearer, call, modern};
use common::oauth::{API, MCP};
use common::{TestHost, json as body_json};
use serde_json::json;

const METADATA: &str = "https://bookmarks.test/.well-known/oauth-protected-resource/mcp";

fn save_args(url: &str) -> serde_json::Value {
    json!({ "url": url, "title": "Example", "description": "A page", "categorySlug": "technology" })
}

#[test]
fn write_tool_without_a_token_is_a_401_challenge() {
    let host = TestHost::new();
    let (status, v, res) = host.mcp(&call("save_bookmark", save_args("https://example.com/a")));
    assert_eq!(status, 401);
    assert_eq!((&v["id"], &v["error"]["code"]), (&json!(1), &json!(-31401)));
    assert_eq!(v["error"]["data"]["code"], "unauthorized");
    let challenge = res.header_value("www-authenticate").unwrap();
    assert_eq!(
        challenge,
        format!("Bearer resource_metadata=\"{METADATA}\"")
    );
    assert_eq!(
        res.header_value("access-control-expose-headers"),
        Some("WWW-Authenticate")
    );
    // The modern era gets the same HTTP-level answer.
    let req = modern(
        "tools/call",
        json!({ "name": "delete_bookmark", "arguments": { "id": 1 } }),
    );
    assert_eq!(host.mcp(&req).0, 401);
    // Nothing was saved; public tools and tools/list need no token.
    let list = body_json(&host.call("GET", "/api/v1/bookmarks"));
    assert_eq!(list["data"]["total"], 0);
    assert_eq!(host.mcp(&call("list_categories", json!({}))).0, 200);
}

#[test]
fn personal_access_token_saves() {
    let host = TestHost::new();
    let req = bearer(
        call("save_bookmark", save_args("https://example.com/b")),
        &host.token,
    );
    let (status, v, _) = host.mcp(&req);
    assert_eq!(status, 200, "{v}");
    let out = &v["result"]["structuredContent"];
    assert_eq!(out["created"], true);
    assert_eq!(out["bookmark"]["url"], "https://example.com/b");
    // Same handler as REST: the bookmark is there.
    let id = out["bookmark"]["id"].as_i64().unwrap();
    let got = body_json(&host.call("GET", &format!("/api/v1/bookmarks/{id}")));
    assert_eq!(got["data"]["title"], "Example");
    // Unknown fields are refused on MCP too (as a tool error).
    let mut args = save_args("https://example.com/c");
    args["tittle"] = json!("typo");
    let (_, v, _) = host.mcp(&bearer(call("save_bookmark", args), &host.token));
    assert_eq!(v["result"]["isError"], true);
}

#[test]
fn read_token_on_a_write_tool_is_403_insufficient_scope() {
    let host = TestHost::new();
    let read = host.make_pat(AccessScope::Read, None);
    let (status, v, res) = host.mcp(&bearer(
        call("save_bookmark", save_args("https://example.com/d")),
        &read,
    ));
    assert_eq!((status, &v["error"]["code"]), (403, &json!(-31403)));
    assert_eq!(v["error"]["data"]["code"], "insufficient_scope");
    let challenge = res.header_value("www-authenticate").unwrap();
    assert!(
        challenge.contains("error=\"insufficient_scope\""),
        "{challenge}"
    );
    assert!(challenge.contains(&format!("resource_metadata=\"{METADATA}\"")));
    // A read token still reads.
    assert_eq!(
        host.mcp(&bearer(call("list_categories", json!({})), &read))
            .0,
        200
    );
}

#[test]
fn a_bad_token_is_refused_even_on_public_tools() {
    let host = TestHost::new();
    let (status, v, res) = host.mcp(&bearer(call("list_categories", json!({})), "bkm_nope"));
    assert_eq!(
        (status, &v["error"]["data"]["code"]),
        (401, &json!("invalid_token"))
    );
    assert!(
        res.header_value("www-authenticate")
            .unwrap()
            .contains("error=\"invalid_token\"")
    );
}

#[test]
fn oauth_tokens_must_be_for_the_mcp_resource() {
    let host = TestHost::for_auth();
    let owner = host.owner();
    let mcp = host.oauth_flow(&owner, MCP);
    let req = bearer(
        call("save_bookmark", save_args("https://example.com/e")),
        &mcp.access,
    );
    let (status, v, _) = host.mcp(&req);
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["result"]["structuredContent"]["created"], true);

    let api = host.oauth_flow(&owner, API);
    let req = bearer(
        call("save_bookmark", save_args("https://example.com/f")),
        &api.access,
    );
    assert_eq!(
        host.mcp(&req).0,
        401,
        "an /api/v1 token is not valid at /mcp"
    );
}

#[test]
fn the_session_cookie_is_ignored() {
    let host = TestHost::for_auth();
    let owner = host.owner();
    let req = call("save_bookmark", save_args("https://example.com/g"))
        .with_header("cookie", &owner.cookie)
        .with_header("x-csrf-token", &owner.csrf);
    assert_eq!(host.mcp(&req).0, 401);
}

#[test]
fn rest_refuses_unknown_fields() {
    let host = TestHost::new();
    let res = host.write(
        "POST",
        "/api/v1/categories",
        &json!({ "name": "A", "slug": "a", "x": 1 }),
    );
    assert_eq!(res.status, 400);
    assert_eq!(body_json(&res)["error"]["code"], "invalid_request");
    let res = host.write(
        "PATCH",
        "/api/v1/bookmarks/1",
        &json!({ "title": "T", "tittle": "U" }),
    );
    assert_eq!(res.status, 400);
    assert!(
        body_json(&res)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("tittle")
    );
}

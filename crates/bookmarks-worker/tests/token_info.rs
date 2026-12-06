//! `GET /api/v1/token`: auth introspection for the CLI. Personal tokens
//! (read, write, expired, revoked), OAuth access tokens, the session, and
//! never the secret.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::auth::AccessScope;
use bookmarks_worker::http::Response;
use common::oauth::{API, MCP};
use common::{TestHost, json, request};
use serde_json::{Value, json};

fn info(host: &TestHost, token: &str) -> Response {
    host.send(
        &request("GET", "/api/v1/token").with_header("authorization", &format!("Bearer {token}")),
    )
}

fn data(res: &Response) -> Value {
    assert_eq!(res.status, 200, "{}", String::from_utf8_lossy(&res.body));
    assert_eq!(res.header_value("cache-control"), Some("no-store"));
    assert!(res.header_value("access-control-allow-origin").is_none());
    json(res)["data"].clone()
}

fn assert_401(res: &Response, invalid_token: bool) {
    assert_eq!(res.status, 401, "{}", String::from_utf8_lossy(&res.body));
    let challenge = res.header_value("www-authenticate").unwrap();
    assert!(
        challenge.contains("resource_metadata=\"https://bookmarks.test/.well-known/oauth-protected-resource/api/v1\""),
        "{challenge}"
    );
    assert_eq!(
        challenge.contains("invalid_token"),
        invalid_token,
        "{challenge}"
    );
}

#[test]
fn personal_tokens_show_scope_name_and_expiry() {
    let host = TestHost::for_auth();
    let body = info(&host, &host.token);
    let text = String::from_utf8_lossy(&body.body).to_string();
    assert_eq!(
        data(&body),
        json!({ "kind": "personal", "scope": "write", "name": "test" })
    );
    assert!(
        !text.contains(&host.token) && !text.contains("bkm_"),
        "{text}"
    );

    let expires = host.now.get() + 30 * 24 * 3600 * 1000;
    let read = host.make_pat(AccessScope::Read, Some(expires));
    let d = data(&info(&host, &read));
    assert_eq!(
        (d["kind"].as_str(), d["scope"].as_str()),
        (Some("personal"), Some("read"))
    );
    // TestHost's clock is 2026-12-06T01:02:03.456Z.
    assert_eq!(d["expires_at"], "2027-01-05T01:02:03.456Z");
}

#[test]
fn expired_revoked_wrong_or_missing_credentials_get_401() {
    let host = TestHost::for_auth();
    let soon = host.make_pat(AccessScope::Write, Some(host.now.get() + 1000));
    assert_eq!(info(&host, &soon).status, 200);
    host.now.set(host.now.get() + 1000);
    assert_401(&info(&host, &soon), true);

    pollster::block_on(bookmarks_worker::auth::pat::revoke(&host, Some(1))).unwrap();
    assert_401(&info(&host, &host.token), true);
    assert_401(
        &info(&host, "bkm_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        true,
    );
    assert_401(&host.call("GET", "/api/v1/token"), false);
    let res = host.call("POST", "/api/v1/token");
    assert_eq!(res.status, 405);
}

#[test]
fn oauth_tokens_show_client_audience_and_expiry() {
    let host = TestHost::for_auth();
    let owner = host.owner();
    let api = host.oauth_flow(&owner, API);
    let d = data(&info(&host, &api.access));
    assert_eq!(d["kind"], "oauth");
    assert_eq!(d["scope"], "write");
    assert_eq!(d["name"], "Test Agent");
    assert_eq!(d["resource"], API);
    // Access tokens live one hour.
    assert_eq!(d["expires_at"], "2026-12-06T02:02:03.456Z");
    // A token for /mcp is not for this API.
    let mcp = host.oauth_flow(&owner, MCP);
    assert_401(&info(&host, &mcp.access), true);
    // A refresh token is not an access token.
    assert_401(&info(&host, &api.refresh), true);
}

#[test]
fn the_owner_session_answers_too() {
    let host = TestHost::for_auth();
    let owner = host.owner();
    let res = host.send(&request("GET", "/api/v1/token").with_header("cookie", &owner.cookie));
    let d = data(&res);
    assert_eq!(
        (d["kind"].as_str(), d["scope"].as_str()),
        (Some("session"), Some("write"))
    );
    assert!(d["expires_at"].as_str().unwrap().ends_with('Z'));
}

#[test]
fn openapi_documents_the_route() {
    let host = TestHost::new();
    let doc = json(&host.call("GET", "/api/v1/openapi.json"));
    assert_eq!(
        doc["paths"]["/api/v1/token"]["get"]["operationId"],
        "get_token_info"
    );
}

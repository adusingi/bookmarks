//! MCP OAuth 2.1: discovery, registration, consent, PKCE, redirect URIs,
//! single-use codes, refresh rotation with reuse detection, audience.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::auth::{body, location};
use common::oauth::{API, CHALLENGE, MCP, REDIRECT, error_code, query, tokens};
use common::{TestHost, json, request};
use serde_json::json;

#[test]
fn discovery_documents() {
    let host = TestHost::for_auth();
    let as_meta = json(&host.call("GET", "/.well-known/oauth-authorization-server"));
    assert_eq!(as_meta["issuer"], "https://bookmarks.test");
    assert_eq!(as_meta["code_challenge_methods_supported"], json!(["S256"]));
    assert_eq!(as_meta["client_id_metadata_document_supported"], true);
    assert_eq!(
        as_meta["authorization_response_iss_parameter_supported"],
        true
    );
    for (path, resource) in [
        ("/.well-known/oauth-protected-resource", MCP),
        ("/.well-known/oauth-protected-resource/mcp", MCP),
        ("/.well-known/oauth-protected-resource/api/v1", API),
    ] {
        let res = host.call("GET", path);
        assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
        let doc = json(&res);
        assert_eq!(doc["resource"], resource, "{path}");
        assert_eq!(
            doc["authorization_servers"],
            json!(["https://bookmarks.test"])
        );
    }
    assert_eq!(
        host.call("GET", "/.well-known/oauth-protected-resource/x")
            .status,
        404
    );
    assert_eq!(host.call("OPTIONS", "/oauth/token").status, 204);
}

#[test]
fn registration_validates_metadata() {
    let host = TestHost::for_auth();
    for bad in [
        json!({ "redirect_uris": ["http://evil.test/cb"] }),
        json!({ "redirect_uris": [] }),
        json!({ "redirect_uris": [REDIRECT], "grant_types": ["client_credentials"] }),
        json!({ "redirect_uris": [REDIRECT], "token_endpoint_auth_method": "private_key_jwt" }),
    ] {
        assert_eq!(host.register_raw(&bad).status, 400, "{bad}");
    }
    // Default method (RFC 7591): client_secret_basic, so a secret is issued.
    let res = host.register_raw(&json!({ "redirect_uris": [REDIRECT] }));
    let reg = json(&res);
    assert!(reg["client_secret"].as_str().unwrap().starts_with("bkms_"));
    let client_id = reg["client_id"].as_str().unwrap();
    let o = host.owner();
    let code = host.code(&o, client_id, MCP);
    // Without the secret: invalid_client.
    let res = host.exchange(client_id, &code);
    assert_eq!(res.status, 401);
    assert_eq!(error_code(&res), "invalid_client");
}

#[test]
fn full_flow_with_consent() {
    let host = TestHost::for_auth();
    let client_id = host.register();
    let params = TestHost::auth_params(&client_id, MCP);
    // Signed out: to the login page and back.
    let res = host.authorize_get(&params, "");
    assert_eq!(res.status, 303);
    assert!(location(&res).starts_with("/login?next=%2Foauth%2Fauthorize%3F"));

    let o = host.owner();
    let page = host.authorize_get(&params, &o.cookie);
    assert_eq!(page.status, 200);
    let html = body(&page);
    assert!(html.contains("Allow Test Agent?") && html.contains("client.test"));
    assert!(html.contains("Allow read only"));

    // A wrong CSRF token: refused.
    let stolen = common::oauth::Owner {
        cookie: o.cookie.clone(),
        csrf: "wrong".into(),
    };
    assert_eq!(host.consent(&stolen, &params, "allow").status, 403);

    let deny = host.consent(&o, &params, "deny");
    assert_eq!(query(&deny, "error").as_deref(), Some("access_denied"));
    assert_eq!(query(&deny, "state").as_deref(), Some("xyz"));

    let res = host.consent(&o, &params, "allow");
    assert!(location(&res).starts_with(REDIRECT));
    assert_eq!(
        query(&res, "iss").as_deref(),
        Some("https://bookmarks.test")
    );
    assert_eq!(query(&res, "state").as_deref(), Some("xyz"));
    let code = query(&res, "code").unwrap();
    let res = host.exchange(&client_id, &code);
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("cache-control"), Some("no-store"));
    let reply = json(&res);
    assert_eq!(reply["token_type"], "Bearer");
    assert_eq!(reply["expires_in"], 3600);
    assert_eq!(reply["scope"], "read write");
    let t = tokens(&res, client_id);
    assert!(t.access.starts_with("bkma_") && t.refresh.starts_with("bkmr_"));
    // Only hashes are stored.
    let stored: i64 = host
        .db
        .query_row(
            "SELECT count(*) FROM oauth_tokens WHERE token_hash IN (?1, ?2)",
            [&t.access, &t.refresh],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, 0);
    // Tokens and codes never reach the log.
    assert!(
        host.logs
            .borrow()
            .iter()
            .all(|l| !l.contains("bkma_") && !l.contains("bkmr_") && !l.contains(&code))
    );
}

#[test]
fn pkce_is_required_and_checked() {
    let host = TestHost::for_auth();
    let client_id = host.register();
    let o = host.owner();
    for (key, value) in [
        ("code_challenge_method", "plain"),
        ("code_challenge", "short"),
    ] {
        let mut params = TestHost::auth_params(&client_id, MCP);
        params.retain(|(k, _)| k != key);
        params.push((key.into(), value.into()));
        let res = host.consent(&o, &params, "allow");
        assert_eq!(
            query(&res, "error").as_deref(),
            Some("invalid_request"),
            "{key}"
        );
    }
    let code = host.code(&o, &client_id, MCP);
    let res = host.token_call(&[
        ("grant_type", "authorization_code"),
        ("client_id", &client_id),
        ("code", &code),
        (
            "code_verifier",
            "wrong-verifier-wrong-verifier-wrong-verifier-x",
        ),
    ]);
    assert_eq!(res.status, 400);
    assert_eq!(error_code(&res), "invalid_grant");
    // The failed attempt used the code up.
    assert_eq!(
        error_code(&host.exchange(&client_id, &code)),
        "invalid_grant"
    );
    assert_eq!(CHALLENGE.len(), 43);
}

#[test]
fn redirect_uri_must_match() {
    let host = TestHost::for_auth();
    let client_id = host.register();
    let o = host.owner();
    let mut params = TestHost::auth_params(&client_id, MCP);
    params.retain(|(k, _)| k != "redirect_uri");
    params.push(("redirect_uri".into(), "https://client.test/other".into()));
    let res = host.authorize_get(&params, &o.cookie);
    // Shown on the page, never redirected to.
    assert_eq!(res.status, 400);
    assert!(res.header_value("location").is_none());
    let res = host.consent(&o, &params, "allow");
    assert_eq!(res.status, 400);

    let code = host.code(&o, &client_id, MCP);
    let res = host.token_call(&[
        ("grant_type", "authorization_code"),
        ("client_id", &client_id),
        ("code", &code),
        ("redirect_uri", "https://client.test/other"),
        ("code_verifier", common::oauth::VERIFIER),
    ]);
    assert_eq!(error_code(&res), "invalid_grant");
    // An unknown client is refused on the page too.
    let unknown = TestHost::auth_params("bkmc_nope", MCP);
    assert_eq!(host.authorize_get(&unknown, &o.cookie).status, 400);
}

#[test]
fn codes_are_single_use_and_reuse_revokes() {
    let host = TestHost::for_auth();
    let client_id = host.register();
    let o = host.owner();
    let code = host.code(&o, &client_id, API);
    let first = tokens(&host.exchange(&client_id, &code), client_id.clone());
    assert_eq!(host.bearer_write(&first.access, "one").status, 200);
    let again = host.exchange(&client_id, &code);
    assert_eq!(error_code(&again), "invalid_grant");
    // The tokens of the first exchange are revoked.
    assert_eq!(host.bearer_write(&first.access, "two").status, 401);
    // Codes expire after 10 minutes.
    let late = host.code(&o, &client_id, API);
    host.now.set(host.now.get() + 10 * 60 * 1000);
    assert_eq!(
        error_code(&host.exchange(&client_id, &late)),
        "invalid_grant"
    );
}

#[test]
fn refresh_rotates_and_reuse_revokes_the_family() {
    let host = TestHost::for_auth();
    let o = host.owner();
    let t = host.oauth_flow(&o, API);
    let res = host.refresh(&t.client_id, &t.refresh);
    assert_eq!(res.status, 200);
    let next = tokens(&res, t.client_id.clone());
    assert_ne!(next.refresh, t.refresh);
    assert_eq!(host.bearer_write(&next.access, "fresh").status, 200);
    // Another client cannot use it (and does not use it up).
    let other = host.register();
    assert_eq!(
        error_code(&host.refresh(&other, &next.refresh)),
        "invalid_grant"
    );
    // The old refresh token again: the whole family ends.
    assert_eq!(
        error_code(&host.refresh(&t.client_id, &t.refresh)),
        "invalid_grant"
    );
    assert_eq!(host.bearer_write(&next.access, "gone").status, 401);
    assert_eq!(
        error_code(&host.refresh(&t.client_id, &next.refresh)),
        "invalid_grant"
    );
}

#[test]
fn access_tokens_expire_and_are_audience_bound() {
    let host = TestHost::for_auth();
    let o = host.owner();
    // A token for /mcp is refused at /api/v1.
    let mcp = host.oauth_flow(&o, MCP);
    let res = host.bearer_write(&mcp.access, "x");
    assert_eq!(res.status, 401);
    assert_eq!(json(&res)["error"]["code"], "invalid_token");
    // A token for /api/v1 works there, for one hour.
    let api = host.oauth_flow(&o, API);
    assert_eq!(host.bearer_write(&api.access, "music").status, 200);
    host.now.set(host.now.get() + 60 * 60 * 1000);
    assert_eq!(host.bearer_write(&api.access, "film").status, 401);
    // A refresh with another resource is refused.
    let res = host.token_call(&[
        ("grant_type", "refresh_token"),
        ("client_id", &api.client_id),
        ("refresh_token", &api.refresh),
        ("resource", MCP),
    ]);
    assert_eq!(error_code(&res), "invalid_target");
    // An unknown resource at the authorization request.
    let mut params = TestHost::auth_params(&api.client_id, "https://evil.test/mcp");
    params.retain(|(k, _)| k != "scope");
    let res = host.consent(&o, &params, "allow");
    assert_eq!(query(&res, "error").as_deref(), Some("invalid_target"));
}

#[test]
fn read_only_grants_cannot_write() {
    let host = TestHost::for_auth();
    let client_id = host.register();
    let o = host.owner();
    let res = host.consent(&o, &TestHost::auth_params(&client_id, API), "allow_read");
    let code = query(&res, "code").unwrap();
    let res = host.exchange(&client_id, &code);
    assert_eq!(json(&res)["scope"], "read");
    let t = tokens(&res, client_id);
    let res = host.bearer_write(&t.access, "x");
    assert_eq!(res.status, 403);
    assert_eq!(json(&res)["error"]["code"], "insufficient_scope");
    let challenge = res.header_value("www-authenticate").unwrap();
    assert!(challenge.contains("error=\"insufficient_scope\"") && challenge.contains("write"));
}

#[test]
fn revocation_endpoint_ends_the_grant() {
    let host = TestHost::for_auth();
    let o = host.owner();
    let t = host.oauth_flow(&o, API);
    let res = host.send(&common::auth::form(
        "/oauth/revoke",
        &[("token", &t.refresh), ("client_id", &t.client_id)],
        "",
    ));
    assert_eq!(res.status, 200);
    assert_eq!(host.bearer_write(&t.access, "x").status, 401);
    // An unknown token is fine too.
    let res = host.send(&common::auth::form(
        "/oauth/revoke",
        &[("token", "nope"), ("client_id", &t.client_id)],
        "",
    ));
    assert_eq!(res.status, 200);
    assert_eq!(host.call("GET", "/oauth/token").status, 405);
    assert_eq!(host.send(&request("GET", "/oauth/nope")).status, 404);
}

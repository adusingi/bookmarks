//! MCP OAuth 2.1: PKCE and redirect URI checks.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::TestHost;
use common::oauth::{CHALLENGE, MCP, error_code, query};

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

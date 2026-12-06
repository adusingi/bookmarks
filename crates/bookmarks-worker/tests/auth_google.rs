//! "Continue with Google": PKCE, state, and only a verified `OWNER_EMAIL`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bookmarks_worker::auth::{GOOGLE_AUTH_URL, GOOGLE_TOKEN_URL};
use bookmarks_worker::http::Response;
use common::auth::{OWNER, body, location, set_cookie};
use common::{TestHost, request};
use serde_json::{Value, json};
use url::Url;

const CLIENT_ID: &str = "client.apps.googleusercontent.com";

fn google_host() -> TestHost {
    let host = TestHost::for_auth();
    host.set_var("GOOGLE_CLIENT_ID", CLIENT_ID);
    host.set_var("GOOGLE_CLIENT_SECRET", "client-secret");
    host
}

/// Start a sign-in; returns (state, nonce, the state cookie).
fn start(host: &TestHost) -> (String, String, String) {
    let res = host.call("GET", "/login/google?next=/admin");
    assert_eq!(res.status, 303);
    let url = Url::parse(location(&res)).unwrap();
    assert!(url.as_str().starts_with(GOOGLE_AUTH_URL));
    let q = |k: &str| {
        url.query_pairs()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.into_owned())
            .unwrap()
    };
    assert_eq!(q("client_id"), CLIENT_ID);
    assert_eq!(
        q("redirect_uri"),
        "https://bookmarks.test/login/google/callback"
    );
    assert_eq!(q("response_type"), "code");
    assert_eq!(q("scope"), "openid email");
    assert_eq!(q("code_challenge_method"), "S256");
    assert_eq!(q("code_challenge").len(), 43);
    let cookie = set_cookie(&res, "bookmarks_google_state").unwrap();
    assert_eq!(cookie, q("state"));
    (q("state"), q("nonce"), cookie)
}

fn id_token(claims: &Value) -> String {
    let enc = |v: &Value| URL_SAFE_NO_PAD.encode(v.to_string());
    format!("{}.{}.sig", enc(&json!({ "alg": "RS256" })), enc(claims))
}

fn claims(nonce: &str, email: &str, verified: Value) -> Value {
    json!({
        "iss": "https://accounts.google.com",
        "aud": CLIENT_ID,
        "exp": 1_796_518_923 + 3600,
        "nonce": nonce,
        "email": email,
        "email_verified": verified,
    })
}

fn callback(host: &TestHost, state: &str, cookie: &str, claims: &Value) -> Response {
    let reply = json!({ "access_token": "at", "id_token": id_token(claims) });
    host.answer(GOOGLE_TOKEN_URL, 200, reply.to_string());
    let req = request(
        "GET",
        &format!("/login/google/callback?state={state}&code=c0de"),
    )
    .with_header("cookie", &format!("bookmarks_google_state={cookie}"));
    host.send(&req)
}

#[test]
fn verified_owner_signs_in() {
    let host = google_host();
    let (state, nonce, cookie) = start(&host);
    let res = callback(
        &host,
        &state,
        &cookie,
        &claims(&nonce, "OWNER@example.com", json!(true)),
    );
    assert_eq!(res.status, 303, "{}", body(&res));
    assert_eq!(location(&res), "/admin");
    assert!(set_cookie(&res, "bookmarks_session").is_some());
    // The code went to Google with the PKCE verifier.
    let sent = host.fetched.borrow();
    let exchange = sent.iter().find(|o| o.url == GOOGLE_TOKEN_URL).unwrap();
    let form = exchange.body.as_deref().unwrap();
    assert!(form.contains("code=c0de") && form.contains("code_verifier="));
    assert!(form.contains("grant_type=authorization_code"));
    drop(sent);
    // The state is single use.
    let again = callback(&host, &state, &cookie, &claims(&nonce, OWNER, json!(true)));
    assert_eq!(again.status, 403);
}

#[test]
fn unverified_or_other_email_is_refused() {
    let host = google_host();
    for (email, verified) in [
        (OWNER, json!(false)),
        (OWNER, Value::Null),
        ("other@example.com", json!(true)),
    ] {
        let (state, nonce, cookie) = start(&host);
        let res = callback(
            &host,
            &state,
            &cookie,
            &claims(&nonce, email, verified.clone()),
        );
        assert_eq!(res.status, 403, "{email} {verified}");
        assert_eq!(set_cookie(&res, "bookmarks_session"), None);
        assert!(body(&res).contains("Google sign-in failed"));
    }
    // Google has sent the string "true"; it counts.
    let (state, nonce, cookie) = start(&host);
    let res = callback(
        &host,
        &state,
        &cookie,
        &claims(&nonce, OWNER, json!("true")),
    );
    assert_eq!(res.status, 303);
}

#[test]
fn bad_state_nonce_or_audience_is_refused() {
    let host = google_host();
    let (state, nonce, _cookie) = start(&host);
    // Another browser's state cookie.
    let res = callback(
        &host,
        &state,
        "someone-else",
        &claims(&nonce, OWNER, json!(true)),
    );
    assert_eq!(res.status, 403);

    let (state, _, cookie2) = start(&host);
    let res = callback(
        &host,
        &state,
        &cookie2,
        &claims("wrong-nonce", OWNER, json!(true)),
    );
    assert_eq!(res.status, 403);

    let (state, nonce, cookie3) = start(&host);
    let mut c = claims(&nonce, OWNER, json!(true));
    c["aud"] = json!("someone-else.apps.googleusercontent.com");
    assert_eq!(callback(&host, &state, &cookie3, &c).status, 403);

    let (state, nonce, cookie4) = start(&host);
    let mut c = claims(&nonce, OWNER, json!(true));
    c["exp"] = json!(1_796_518_923 - 1);
    assert_eq!(callback(&host, &state, &cookie4, &c).status, 403);
}

#[test]
fn google_routes_need_both_settings() {
    let host = TestHost::for_auth();
    host.set_var("GOOGLE_CLIENT_ID", CLIENT_ID);
    assert_eq!(host.call("GET", "/login/google").status, 404);
    let res = host.call("GET", "/login/google/callback?state=x&code=y");
    assert_eq!(res.status, 403);
    assert!(host.fetched.borrow().is_empty());
}

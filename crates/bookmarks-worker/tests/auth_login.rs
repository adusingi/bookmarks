//! Sign-in by magic link and by `ADMIN_PASSWORD`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::auth::{FROM_ADDRESS, ZEPTOMAIL_URL};
use common::TestHost;
use common::auth::{OWNER, body, form, location, set_cookie, set_cookie_header};
use serde_json::Value;

#[test]
fn login_page_offers_the_configured_methods() {
    let host = TestHost::for_auth();
    let res = host.call("GET", "/login?next=/admin");
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("cache-control"), Some("no-store"));
    let page = body(&res);
    assert!(page.contains("action=\"/login\""));
    assert!(!page.contains("Continue with Google"));
    assert!(!page.contains("/login/password"), "no ADMIN_PASSWORD set");
    let csrf = set_cookie_header(&res, "bookmarks_login_csrf").unwrap();
    assert!(csrf.contains("HttpOnly") && csrf.contains("Secure") && csrf.contains("Path=/login"));

    // Google needs both settings.
    host.set_var("GOOGLE_CLIENT_ID", "id.apps.googleusercontent.com");
    assert!(!body(&host.call("GET", "/login")).contains("Continue with Google"));
    host.set_var("GOOGLE_CLIENT_SECRET", "secret");
    assert!(body(&host.call("GET", "/login")).contains("Continue with Google"));
}

#[test]
fn any_address_gets_the_same_reply() {
    let host = TestHost::for_auth();
    let csrf = host.login_csrf();
    let cookie = format!("bookmarks_login_csrf={csrf}");
    let send = |email: &str| {
        let fields = [
            ("csrf_token", csrf.as_str()),
            ("email", email),
            ("next", "/admin"),
        ];
        host.send(&form("/login", &fields, &cookie))
    };
    let owner = send(" Owner@Example.com ");
    let stranger = send("someone@example.com");
    assert_eq!(owner.status, 303);
    assert_eq!(owner.status, stranger.status);
    assert_eq!(owner.headers, stranger.headers);
    assert_eq!(owner.body, stranger.body);
    assert_eq!(location(&owner), "/login?sent=1&next=%2Fadmin");
    // Only the owner's request made a token.
    let tokens: i64 = host
        .db
        .query_row("SELECT count(*) FROM auth_tokens", [], |r| r.get(0))
        .unwrap();
    assert_eq!(tokens, 1);
    assert!(body(&host.call("GET", "/login?sent=1")).contains("If that address is the owner"));
}

#[test]
fn magic_link_goes_out_over_zeptomail() {
    let host = TestHost::for_auth();
    host.set_var("ZEPTOMAIL_SEND_MAIL_TOKEN", "Zoho-enczapikey zepto-secret");
    assert_eq!(host.ask_link("someone@example.com"), None);
    assert!(host.background.borrow().is_empty());
    assert_eq!(
        host.ask_link(OWNER),
        None,
        "not logged when a provider is set"
    );
    let sent = host.background.borrow();
    assert_eq!(sent.len(), 1);
    let mail = &sent[0];
    assert_eq!((mail.method, mail.url.as_str()), ("POST", ZEPTOMAIL_URL));
    assert!(
        mail.headers
            .contains(&("authorization", "Zoho-enczapikey zepto-secret".into()))
    );
    let payload: Value = serde_json::from_str(mail.body.as_deref().unwrap()).unwrap();
    assert_eq!(payload["from"]["address"], FROM_ADDRESS);
    assert_eq!(payload["to"][0]["email_address"]["address"], OWNER);
    let text = payload["textbody"].as_str().unwrap();
    assert!(text.contains("https://bookmarks.test/login/email?token="));
    // Only the hash is stored.
    let token = text
        .split("token=")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let stored: String = host
        .db
        .query_row("SELECT token_hash FROM auth_tokens", [], |r| r.get(0))
        .unwrap();
    assert_ne!(stored, token);
    assert_eq!(stored.len(), 64);
}

#[test]
fn magic_link_is_single_use() {
    let host = TestHost::for_auth();
    let token = host.ask_link(OWNER).unwrap();
    // Opening the link only shows a confirm form.
    let confirm = host.call("GET", &format!("/login/email?token={token}"));
    assert_eq!(confirm.status, 200);
    assert!(body(&confirm).contains(&format!("name=\"token\" value=\"{token}\"")));
    assert_eq!(set_cookie(&confirm, "bookmarks_session"), None);

    let first = host.use_link(&token);
    assert_eq!(first.status, 303);
    assert_eq!(location(&first), "/admin");
    let session = set_cookie_header(&first, "bookmarks_session").unwrap();
    for part in [
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=1209600",
    ] {
        assert!(session.contains(part), "{session}");
    }
    let again = host.use_link(&token);
    assert_eq!(again.status, 400);
    assert!(body(&again).contains("not valid"));
    assert_eq!(set_cookie(&again, "bookmarks_session"), None);
}

#[test]
fn magic_link_expires_after_15_minutes() {
    let host = TestHost::for_auth();
    let token = host.ask_link(OWNER).unwrap();
    host.now.set(host.now.get() + 15 * 60 * 1000);
    assert_eq!(host.use_link(&token).status, 400);

    let token = host.ask_link(OWNER).unwrap();
    host.now.set(host.now.get() + 15 * 60 * 1000 - 1);
    assert_eq!(host.use_link(&token).status, 303);
}

#[test]
fn forms_need_csrf_and_are_rate_limited() {
    let host = TestHost::for_auth();
    let token = host.ask_link(OWNER).unwrap();
    // No cookie, or a field that does not match it.
    let bare = form("/login/email", &[("token", &token)], "");
    assert_eq!(host.send(&bare).status, 403);
    let csrf = host.login_csrf();
    let other = host.login_csrf();
    let wrong = form(
        "/login/email",
        &[("token", &token), ("csrf_token", &other)],
        &format!("bookmarks_login_csrf={csrf}x"),
    );
    assert_eq!(host.send(&wrong).status, 403);

    host.allow_auth.set(false);
    let limited = host.use_link(&token);
    assert_eq!(limited.status, 429);
    assert_eq!(limited.header_value("retry-after"), Some("60"));
    host.allow_auth.set(true);
    // The refused attempts did not use the token up.
    assert_eq!(host.use_link(&token).status, 303);
}

#[test]
fn next_is_kept_and_kept_local() {
    let host = TestHost::for_auth();
    host.login_form("/login", &[("email", OWNER), ("next", "/save?url=x")]);
    let token = host
        .logs
        .borrow()
        .last()
        .unwrap()
        .split("token=")
        .nth(1)
        .unwrap()
        .to_owned();
    assert_eq!(location(&host.use_link(&token)), "/save?url=x");

    host.login_form("/login", &[("email", OWNER), ("next", "//evil.test/")]);
    let token = host
        .logs
        .borrow()
        .last()
        .unwrap()
        .split("token=")
        .nth(1)
        .unwrap()
        .to_owned();
    assert_eq!(location(&host.use_link(&token)), "/admin");
}

#[test]
fn password_only_without_an_email_provider() {
    let host = TestHost::for_auth();
    host.set_var("ADMIN_PASSWORD", "correct horse battery");
    assert!(body(&host.call("GET", "/login")).contains("/login/password"));
    let wrong = host.login_form("/login/password", &[("password", "correct horse")]);
    assert_eq!(wrong.status, 401);
    assert_eq!(set_cookie(&wrong, "bookmarks_session"), None);
    let right = host.login_form("/login/password", &[("password", "correct horse battery")]);
    assert_eq!(right.status, 303);
    assert!(set_cookie(&right, "bookmarks_session").is_some());

    // An email provider turns the password off.
    host.set_var("ZEPTOMAIL_SEND_MAIL_TOKEN", "zepto-secret");
    assert!(!body(&host.call("GET", "/login")).contains("/login/password"));
    let off = host.login_form("/login/password", &[("password", "correct horse battery")]);
    assert_ne!(off.status, 303);
    assert_eq!(set_cookie(&off, "bookmarks_session"), None);

    // A short password is never accepted.
    host.set_var("ZEPTOMAIL_SEND_MAIL_TOKEN", "");
    host.set_var("ADMIN_PASSWORD", "short");
    assert_ne!(
        host.login_form("/login/password", &[("password", "short")])
            .status,
        303
    );
}

//! Sessions: page guard, CSRF on cookie writes, logout, expiry.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::auth::{self, OwnerSession};
use common::auth::{form, location, set_cookie_header};
use common::{TestHost, json, request};
use serde_json::json;

fn page_session(host: &TestHost, cookie: &str) -> Option<OwnerSession> {
    let req = request("GET", "/admin").with_header("cookie", cookie);
    pollster::block_on(auth::page_owner(host, &req))
}

fn cookie_write(host: &TestHost, cookie: &str, csrf: Option<&str>) -> u16 {
    let mut req = request("POST", "/api/v1/categories")
        .with_header("cookie", cookie)
        .with_header("content-type", "application/json");
    if let Some(csrf) = csrf {
        req = req.with_header("x-csrf-token", csrf);
    }
    req.body = serde_json::to_vec(&json!({ "name": "Music", "slug": "music" })).unwrap();
    host.send(&req).status
}

#[test]
fn pages_refuse_without_a_session() {
    let host = TestHost::for_auth();
    assert!(page_session(&host, "").is_none());
    assert!(page_session(&host, "bookmarks_session=forged").is_none());
    let unknown = "bookmarks_session=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    assert!(page_session(&host, unknown).is_none());

    let redirect = auth::login_redirect(&request("GET", "/save?url=https%3A%2F%2Fa.test"));
    assert_eq!(redirect.status, 303);
    assert_eq!(
        location(&redirect),
        "/login?next=%2Fsave%3Furl%3Dhttps%253A%252F%252Fa.test"
    );

    let id = host.sign_in();
    let cookie = format!("other=1; bookmarks_session={id}");
    let session = page_session(&host, &cookie).unwrap();
    assert_eq!(session.csrf_token().len(), 64);
    assert!(session.verify_csrf(&session.csrf_token()));
    assert!(!session.verify_csrf("nope"));
}

#[test]
fn cookie_writes_need_the_csrf_token() {
    let host = TestHost::for_auth();
    let id = host.sign_in();
    let cookie = format!("bookmarks_session={id}");
    let csrf = page_session(&host, &cookie).unwrap().csrf_token();

    assert_eq!(cookie_write(&host, &cookie, None), 403);
    assert_eq!(cookie_write(&host, &cookie, Some("wrong")), 403);
    assert_eq!(cookie_write(&host, "", Some(&csrf)), 401);
    assert_eq!(cookie_write(&host, &cookie, Some(&csrf)), 200);
    // The error is the API envelope.
    let mut req = request("DELETE", "/api/v1/bookmarks/1").with_header("cookie", &cookie);
    req.body.clear();
    let res = host.send(&req);
    assert_eq!(res.status, 403);
    assert_eq!(json(&res)["error"]["code"], "csrf_invalid");
    // Bearer writes need no CSRF token.
    let bearer = host.write(
        "POST",
        "/api/v1/categories",
        &json!({ "name": "Film", "slug": "film" }),
    );
    assert_eq!(bearer.status, 200);
}

#[test]
fn logout_revokes_the_session() {
    let host = TestHost::for_auth();
    let id = host.sign_in();
    let cookie = format!("bookmarks_session={id}");
    let csrf = page_session(&host, &cookie).unwrap().csrf_token();

    // Without the CSRF token nothing happens.
    let refused = host.send(&form("/logout", &[], &cookie));
    assert_eq!(refused.status, 403);
    assert!(page_session(&host, &cookie).is_some());

    let out = host.send(&form("/logout", &[("csrf_token", &csrf)], &cookie));
    assert_eq!(out.status, 303);
    assert_eq!(location(&out), "/login?signed_out=1");
    let cleared = set_cookie_header(&out, "bookmarks_session").unwrap();
    assert!(cleared.contains("Max-Age=0"));
    // The old cookie no longer works, even if the browser keeps it.
    assert!(page_session(&host, &cookie).is_none());
    assert_eq!(cookie_write(&host, &cookie, Some(&csrf)), 401);
    let revoked: i64 = host
        .db
        .query_row(
            "SELECT count(*) FROM sessions WHERE revoked_at IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(revoked, 1);
}

#[test]
fn sessions_expire_after_14_days_and_store_only_hashes() {
    let host = TestHost::for_auth();
    let id = host.sign_in();
    let cookie = format!("bookmarks_session={id}");
    let stored: String = host
        .db
        .query_row("SELECT session_hash FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_ne!(stored, id);
    host.now.set(host.now.get() + 14 * 24 * 60 * 60 * 1000 - 1);
    assert!(page_session(&host, &cookie).is_some());
    host.now.set(host.now.get() + 1);
    assert!(page_session(&host, &cookie).is_none());
}

#[test]
fn signed_in_login_page_redirects() {
    let host = TestHost::for_auth();
    let id = host.sign_in();
    let req = request("GET", "/login?next=/admin")
        .with_header("cookie", &format!("bookmarks_session={id}"));
    let res = host.send(&req);
    assert_eq!(res.status, 303);
    assert_eq!(location(&res), "/admin");
}

//! Personal access tokens: bearer checks on `/api/v1` and the
//! `/admin/tokens` page (session + CSRF only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::auth::AccessScope;
use common::auth::{body, form, location};
use common::{TestHost, json, request};

#[test]
fn wrong_expired_and_revoked_tokens_are_refused() {
    let host = TestHost::for_auth();
    assert_eq!(host.bearer_write(&host.token, "ok").status, 200);
    for bad in [
        "bkm_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned(),
        format!("{}x", host.token),
        "not-a-token".to_owned(),
        String::new(),
    ] {
        let res = host.bearer_write(&bad, "nope");
        assert_eq!(res.status, 401, "{bad}");
        assert_eq!(json(&res)["error"]["code"], "invalid_token");
    }
    // Basic is not a bearer token.
    let mut req = request("POST", "/api/v1/categories")
        .with_header("authorization", &format!("Basic {}", host.token));
    req.body = b"{}".to_vec();
    assert_eq!(host.send(&req).status, 401);

    let soon = host.make_pat(AccessScope::Write, Some(host.now.get() + 1000));
    assert_eq!(host.bearer_write(&soon, "soon").status, 200);
    host.now.set(host.now.get() + 1000);
    assert_eq!(host.bearer_write(&soon, "late").status, 401);

    let id: i64 = host
        .db
        .query_row("SELECT id FROM personal_tokens WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    pollster::block_on(bookmarks_worker::auth::pat::revoke(&host, Some(id))).unwrap();
    assert_eq!(host.bearer_write(&host.token, "gone").status, 401);
}

#[test]
fn read_tokens_cannot_write() {
    let host = TestHost::for_auth();
    let read = host.make_pat(AccessScope::Read, None);
    let res = host.bearer_write(&read, "x");
    assert_eq!(res.status, 403);
    assert_eq!(json(&res)["error"]["code"], "insufficient_scope");
    assert!(
        res.header_value("www-authenticate")
            .unwrap()
            .contains("insufficient_scope")
    );
    // Reads stay open.
    let req = request("GET", "/api/v1/categories")
        .with_header("authorization", &format!("Bearer {read}"));
    assert_eq!(host.send(&req).status, 200);
}

#[test]
fn tokens_are_hashed_and_track_last_use() {
    let host = TestHost::for_auth();
    let (hash, hint, used): (String, String, Option<i64>) = host
        .db
        .query_row(
            "SELECT token_hash, hint, last_used_at FROM personal_tokens",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_ne!(hash, host.token);
    assert_eq!(hint, host.token[..8]);
    assert!(host.token.starts_with("bkm_") && used.is_none());
    host.bearer_write(&host.token, "a");
    let used: Option<i64> = host
        .db
        .query_row("SELECT last_used_at FROM personal_tokens", [], |r| r.get(0))
        .unwrap();
    assert_eq!(used, Some(host.now.get()));
}

#[test]
fn admin_page_needs_a_session_and_csrf() {
    let host = TestHost::for_auth();
    // No session, or only a token: to the login page.
    let res = host.call("GET", "/admin/tokens");
    assert_eq!(location(&res), "/login?next=%2Fadmin%2Ftokens");
    let req = request("POST", "/admin/tokens")
        .with_header("authorization", &format!("Bearer {}", host.token));
    assert_eq!(host.send(&req).status, 303);

    let o = host.owner();
    let fields = [
        ("name", "Shortcut"),
        ("scope", "write"),
        ("expires_days", "90"),
    ];
    let res = host.send(&form("/admin/tokens", &fields, &o.cookie));
    assert_eq!(res.status, 403);
    let mut with_csrf = fields.to_vec();
    with_csrf.push(("csrf_token", &o.csrf));
    let res = host.send(&form("/admin/tokens", &with_csrf, &o.cookie));
    assert_eq!(res.status, 200);
    let page = body(&res);
    let token = page
        .split("value=\"bkm_")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .map(|t| format!("bkm_{t}"))
        .unwrap();
    assert_eq!(host.bearer_write(&token, "via-page").status, 200);

    // The list shows the hint, never the token.
    let list = body(&host.send(&request("GET", "/admin/tokens").with_header("cookie", &o.cookie)));
    assert!(list.contains("Shortcut") && list.contains(&token[..8]));
    assert!(!list.contains(&token));

    // Bad input.
    let bad = [
        ("name", ""),
        ("scope", "write"),
        ("csrf_token", o.csrf.as_str()),
    ];
    assert_eq!(
        host.send(&form("/admin/tokens", &bad, &o.cookie)).status,
        400
    );
    let bad = [
        ("name", "x"),
        ("scope", "admin"),
        ("csrf_token", o.csrf.as_str()),
    ];
    assert_eq!(
        host.send(&form("/admin/tokens", &bad, &o.cookie)).status,
        400
    );
}

#[test]
fn admin_revokes_tokens_grants_and_everything() {
    let host = TestHost::for_auth();
    let o = host.owner();
    let grant = host.oauth_flow(&o, common::oauth::API);
    let list = body(&host.send(&request("GET", "/admin/tokens").with_header("cookie", &o.cookie)));
    assert!(list.contains("Test Agent"));

    let revoke = |fields: &[(&str, &str)]| {
        let mut all = fields.to_vec();
        all.push(("csrf_token", &o.csrf));
        host.send(&form("/admin/tokens/revoke", &all, &o.cookie))
    };
    let res = revoke(&[("kind", "grant"), ("id", "1")]);
    assert_eq!(location(&res), "/admin/tokens?revoked=connection");
    assert_eq!(host.bearer_write(&grant.access, "x").status, 401);

    let second = host.make_pat(AccessScope::Read, None);
    let res = revoke(&[("kind", "token"), ("id", "1")]);
    assert_eq!(location(&res), "/admin/tokens?revoked=token");
    assert_eq!(host.bearer_write(&host.token, "x").status, 401);

    let grant = host.oauth_flow(&o, common::oauth::API);
    revoke(&[("kind", "all")]);
    assert_eq!(host.bearer_write(&grant.access, "x").status, 401);
    let req = request("POST", "/api/v1/categories")
        .with_header("authorization", &format!("Bearer {second}"));
    assert_eq!(host.send(&req).status, 401);
    // Without CSRF nothing happens.
    let res = host.send(&form("/admin/tokens/revoke", &[("kind", "all")], &o.cookie));
    assert_eq!(res.status, 403);
}

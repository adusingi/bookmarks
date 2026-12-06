//! Capture (ticket 04): `/capture` and the bookmarklet's `/save` window.
//! The save is a same-origin form POST with the session's CSRF token; a
//! GET never writes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::http::{Request, Response};
use common::auth::{body, form, location};
use common::{TestHost, request};
use serde_json::json;

const PAGE: &str = "https://example.com/article";
const ANTHROPIC: &str = "https://api.anthropic.com/v1/messages";

fn signed_in() -> (TestHost, String) {
    let host = TestHost::for_auth();
    let cookie = format!("bookmarks_session={}", host.sign_in());
    (host, cookie)
}

fn rows(host: &TestHost) -> i64 {
    host.db
        .query_row("SELECT COUNT(*) FROM resources", [], |r| r.get(0))
        .unwrap()
}

fn get(host: &TestHost, cookie: &str, path: &str) -> Response {
    host.send(&request("GET", path).with_header("cookie", cookie))
}

fn page_csrf(page: &str) -> String {
    let needle = "<meta name=\"csrf-token\" content=\"";
    let start = page.find(needle).unwrap() + needle.len();
    page[start..start + 64].to_owned()
}

/// The save form as a browser on this site sends it.
fn save_form(cookie: &str, fields: &[(&str, &str)]) -> Request {
    form("/save", fields, cookie)
        .with_header("sec-fetch-site", "same-origin")
        .with_header("origin", "https://bookmarks.test")
}

#[test]
fn pages_need_the_owner_and_keep_the_query() {
    let host = TestHost::for_auth();
    let res = host.call("GET", "/save?url=https%3A%2F%2Fexample.com%2F&title=A");
    assert_eq!(res.status, 303);
    assert_eq!(
        location(&res),
        "/login?next=%2Fsave%3Furl%3Dhttps%253A%252F%252Fexample.com%252F%26title%3DA"
    );
    let res = host.call("GET", "/capture");
    assert_eq!(
        (res.status, location(&res)),
        (303, "/login?next=%2Fcapture")
    );
    // A POST without a session is sent to sign in, and nothing is saved.
    let res = host.send(&save_form("", &[("url", PAGE), ("csrf_token", "x")]));
    assert_eq!(res.status, 303);
    assert_eq!(rows(&host), 0);
    let bad = request("GET", "/save").with_header("cookie", "bookmarks_session=nope");
    assert_eq!(host.send(&bad).status, 303);
}

#[test]
fn get_prefills_suggests_and_never_writes() {
    let (host, cookie) = signed_in();
    host.set_var("ANTHROPIC_API_KEY", "sk-test");
    host.answer(
        ANTHROPIC,
        200,
        r#"{"content":[{"type":"text","text":"{\"slug\":\"technology\"}"}]}"#,
    );
    let path = "/save?url=https%3A%2F%2Fexample.com%2Farticle&title=%20A%20%3Cb%3Etitle%3C%2Fb%3E%0A&description=About%20D1";
    for method in ["GET", "HEAD"] {
        let res = host.send(&request(method, path).with_header("cookie", &cookie));
        assert_eq!(res.status, 200);
        assert_eq!(res.header_value("cache-control"), Some("no-store"));
        assert_eq!(res.header_value("x-frame-options"), Some("DENY"));
        assert_eq!(res.header_value("referrer-policy"), Some("same-origin"));
    }
    let page = body(&get(&host, &cookie, path));
    assert_eq!(rows(&host), 0, "a GET never writes");
    assert!(page.contains("<h1 class=\"admin-heading\">Save link</h1>"));
    assert!(page.contains("value=\"https://example.com/article\""));
    // Collapsed, trimmed and escaped.
    assert!(
        page.contains("value=\"A &#60;b&#62;title&#60;/b&#62;\""),
        "{page}"
    );
    assert!(page.contains(">About D1</textarea>"));
    assert!(page.contains("<option value=\"technology\" selected>"));
    assert!(page.contains("Suggested by AI."));
    assert!(page.contains(&format!(
        "<input type=\"hidden\" name=\"csrf_token\" value=\"{}\">",
        page_csrf(&page)
    )));
    assert!(page.contains(">Save</button>"));
}

#[test]
fn get_without_ai_key_explains_the_fallback() {
    let (host, cookie) = signed_in();
    let page = body(&get(
        &host,
        &cookie,
        "/save?url=https%3A%2F%2Fexample.com%2F&title=A",
    ));
    assert!(page.contains("<option value=\"\">Pick for me</option>"));
    assert!(page.contains("<option value=\"other\" selected>Other</option>"));
    assert!(page.contains("No AI provider is configured; the category is other."));
    // No title: nothing is fetched now, the save reads the page and picks.
    let page = body(&get(
        &host,
        &cookie,
        "/save?url=https%3A%2F%2Fexample.com%2F",
    ));
    assert!(page.contains("come from the page when you save"));
    assert!(page.contains("<option value=\"\" selected>Pick for me</option>"));
    assert!(host.fetched_urls().is_empty());
    let page = body(&get(&host, &cookie, "/save?url=ftp%3A%2F%2Fexample.com%2F"));
    assert!(page.contains("class=\"admin-error\" role=\"alert\""));
}

#[test]
fn known_url_shows_already_saved_and_updates() {
    let (host, cookie) = signed_in();
    let res = host.write(
        "POST",
        "/api/v1/bookmarks",
        &json!({ "url": PAGE, "title": "Stored title", "categorySlug": "japan" }),
    );
    assert_eq!(res.status, 201);
    let page = body(&get(
        &host,
        &cookie,
        "/save?url=https%3A%2F%2Fexample.com%2Farticle&title=New",
    ));
    assert!(page.contains("<h1 class=\"admin-heading\">Already saved</h1>"));
    assert!(page.contains("Saved on 2026-12-06 in Japan."));
    assert!(page.contains("value=\"Stored title\""));
    assert!(page.contains("<option value=\"japan\" selected>"));
    assert!(page.contains(">Update</button>"));
    let csrf = page_csrf(&page);
    let res = host.send(&save_form(
        &cookie,
        &[
            ("csrf_token", &csrf),
            ("url", PAGE),
            ("title", "Better title"),
            ("description", ""),
            ("category", "japan"),
        ],
    ));
    assert_eq!(res.status, 200);
    let page = body(&res);
    assert!(page.contains("<h1 class=\"admin-heading\">Updated</h1>"));
    assert!(page.contains("<p class=\"save-done-title\">Better title</p>"));
    assert_eq!(rows(&host), 1);
}

#[test]
fn post_saves_with_csrf_from_this_site() {
    let (host, cookie) = signed_in();
    let csrf = page_csrf(&body(&get(&host, &cookie, "/save")));
    let res = host.send(&save_form(
        &cookie,
        &[
            ("csrf_token", &csrf),
            ("url", PAGE),
            ("title", "A title"),
            ("description", "Some text"),
            ("category", "technology"),
        ],
    ));
    assert_eq!(res.status, 200, "{}", body(&res));
    assert_eq!(res.header_value("cache-control"), Some("no-store"));
    let page = body(&res);
    assert!(page.contains("data-save-done"));
    assert!(page.contains("<h1 class=\"admin-heading\">Saved</h1>"));
    assert!(page.contains("<span class=\"save-chip\">Technology</span>"));
    assert!(page.contains("href=\"/\">Back to the board</a>"));
    let (title, cat): (String, String) = host
        .db
        .query_row(
            "SELECT r.title, c.slug FROM resources r JOIN categories c ON c.id = r.category_id",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((title.as_str(), cat.as_str()), ("A title", "technology"));
}

#[test]
fn cross_site_and_bad_csrf_posts_fail() {
    let (host, cookie) = signed_in();
    let csrf = page_csrf(&body(&get(&host, &cookie, "/save")));
    let fields = [("csrf_token", csrf.as_str()), ("url", PAGE), ("title", "T")];
    // No token, a wrong token.
    for token in [None, Some("0".repeat(64))] {
        let mut f = vec![("url", PAGE), ("title", "T")];
        if let Some(t) = &token {
            f.push(("csrf_token", t));
        }
        let res = host.send(&save_form(&cookie, &f));
        assert_eq!(res.status, 403);
        assert!(body(&res).contains("The form expired."));
    }
    // The right token, but the browser says the form is from another site.
    let cross = [
        ("sec-fetch-site", "cross-site"),
        ("sec-fetch-site", "same-site"),
        ("origin", "https://evil.test"),
        ("origin", "null"),
    ];
    for (name, value) in cross {
        let req = form("/save", &fields, &cookie).with_header(name, value);
        let res = host.send(&req);
        assert_eq!(res.status, 403, "{name}: {value}");
    }
    assert_eq!(rows(&host), 0);
    // Other methods.
    let res = host.send(&request("PUT", "/save").with_header("cookie", &cookie));
    assert_eq!(res.status, 405);
    assert_eq!(res.header_value("allow"), Some("GET, HEAD, POST"));
}

#[test]
fn failed_save_keeps_the_form() {
    let (host, cookie) = signed_in();
    let csrf = page_csrf(&body(&get(&host, &cookie, "/save")));
    let res = host.send(&save_form(
        &cookie,
        &[
            ("csrf_token", &csrf),
            ("url", "javascript:alert(1)"),
            ("title", "x"),
        ],
    ));
    assert_eq!(res.status, 400);
    let page = body(&res);
    assert!(page.contains("class=\"admin-error\" role=\"alert\""));
    assert!(page.contains("value=\"javascript:alert(1)\""));
    assert_eq!(rows(&host), 0);
}

#[test]
fn capture_page_has_the_bookmarklet_and_shortcut_steps() {
    let (host, cookie) = signed_in();
    let res = get(&host, &cookie, "/capture");
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("x-frame-options"), Some("DENY"));
    let page = body(&res);
    assert!(
        page.contains("href=\"javascript:(()=&#62;{const d=document"),
        "{page}"
    );
    assert!(page.contains("window.open(&#39;https://bookmarks.test/save?url=&#39;"));
    assert!(page.contains("href=\"/admin/tokens\">Create a write token</a>"));
    // Ticket 09: the Shortcut names its surface; the page links /agents.
    assert!(page.contains("<code>X-Bookmarks-Surface</code> = <code>shortcut</code>"));
    assert!(page.contains("href=\"/agents\">Use with your AI</a>"));
    assert!(
        page.contains(
            "<code class=\"capture-wrap\">https://bookmarks.test/api/v1/bookmarks</code>"
        )
    );
    assert!(page.contains("curl -X POST https://bookmarks.test/api/v1/bookmarks"));
    // The ready-made, signed Shortcut file is offered above the manual steps.
    assert!(page.contains("href=\"/shortcut/save-to-bookmarks.shortcut\""));
    assert!(!page.contains("data-icloud-link-pending"));
    // The admin links here.
    let admin = body(&get(&host, &cookie, "/admin"));
    assert!(admin.contains("href=\"/capture\">Capture</a>"));
    assert_eq!(host.call("POST", "/capture").status, 405);
}

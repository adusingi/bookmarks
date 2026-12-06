//! The HTML pages (ticket 03): `/` and `/admin` from askama templates.
//! Pixel parity with the old Next.js pages is checked with screenshots
//! (docs/rust-agent/screenshots/DIFF.md); these tests check the data, the
//! no-JavaScript filter state, escaping, auth and the links to web/.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::http::Response;
use common::{ROOT, TestHost, read, request};
use serde_json::json;

fn body(res: &Response) -> String {
    String::from_utf8(res.body.clone()).unwrap()
}

/// A board with seven populated categories (more than five: "+N more").
fn busy_host() -> TestHost {
    let host = TestHost::for_auth();
    let cats = [
        "ai-ml", "africa", "business", "design", "japan", "science", "tools",
    ];
    for (i, slug) in cats.iter().enumerate() {
        let res = host.write(
            "POST",
            "/api/v1/bookmarks",
            &json!({ "url": format!("https://example.com/{i}"), "title": format!("Link {i}"),
                     "description": "d", "categorySlug": slug }),
        );
        assert_eq!(res.status, 201, "{}", body(&res));
    }
    host
}

fn page_csrf(page: &str) -> String {
    let needle = "<meta name=\"csrf-token\" content=\"";
    let start = page.find(needle).unwrap() + needle.len();
    page[start..start + page[start..].find('"').unwrap()].to_owned()
}

fn count(page: &str, needle: &str) -> usize {
    page.matches(needle).count()
}

#[test]
fn board_lists_links_and_the_first_four_filters() {
    let host = busy_host();
    let res = host.call("GET", "/");
    assert_eq!(res.status, 200);
    assert_eq!(
        res.header_value("content-type"),
        Some("text/html; charset=utf-8")
    );
    let page = body(&res);
    assert_eq!(count(&page, "<article class=\"link-card\""), 7);
    assert_eq!(
        count(
            &page,
            "<article class=\"link-card\" data-category=\"tools\">"
        ),
        1
    );
    // "All links" + 7 categories; the last 3 are behind "+3 more".
    assert_eq!(count(&page, "class=\"filter-button\""), 8);
    assert_eq!(count(&page, "\" hidden><span>"), 3);
    assert!(page.contains("<span>+3 more</span>"));
    assert!(page.contains(
        "data-active=\"true\"><span>All links</span><span class=\"filter-count\">7</span>"
    ));
    assert!(page.contains("<h1 class=\"board-title\">Curated Links</h1>"));
    assert!(page.contains("Collected by you — newest first"));
    assert!(page.contains("<button type=\"button\" class=\"weather-badge-btn\""));
    // Newest first.
    assert!(page.find("Link 6").unwrap() < page.find("Link 0").unwrap());
}

#[test]
fn category_query_renders_the_filtered_board() {
    let host = busy_host();
    let page = body(&host.call("GET", "/?category=japan"));
    assert_eq!(
        count(
            &page,
            "<article class=\"link-card\" data-category=\"japan\">"
        ),
        1
    );
    assert_eq!(count(&page, "\" hidden><div class=\"link-content\">"), 6);
    // The active filter submits "" (clicking it again clears it), and the
    // form keeps the state for the other buttons.
    assert!(
        page.contains(
            "value=\"\" class=\"filter-button\" data-filter=\"japan\" data-active=\"true\""
        )
    );
    assert!(page.contains("<input type=\"hidden\" name=\"category\" value=\"japan\">"));
    assert!(page.contains("<span class=\"sidebar-toggle-label\">Japan</span>"));
    // Japan is the 5th filter: behind "+N more", so the list is expanded.
    assert!(!page.contains("filter-button--more"));
    assert!(page.contains("<input type=\"hidden\" name=\"more\" value=\"1\">"));
}

#[test]
fn unknown_category_and_more_query() {
    let host = busy_host();
    let page = body(&host.call("GET", "/?category=nope"));
    assert!(!page.contains("\" hidden><div class=\"link-content\">"));
    assert!(page.contains("<span class=\"sidebar-toggle-label\">All links</span>"));
    let page = body(&host.call("GET", "/?more=1"));
    assert!(!page.contains("filter-button--more"));
    assert_eq!(count(&page, "\" hidden><span>"), 0);
}

#[test]
fn board_escapes_text_and_reads_its_settings() {
    let host = TestHost::new();
    let res = host.write(
        "POST",
        "/api/v1/bookmarks",
        &json!({ "url": "https://example.com/x?a=1&b=2", "title": "<script>alert(1)</script> & co",
                 "description": "d", "categorySlug": "other" }),
    );
    assert_eq!(res.status, 201);
    host.set_var("BOARD_TITLE", "Aimable's <links>");
    host.set_var("BOARD_SUMMARY", "Mine");
    host.set_var("WEATHER_LAT", "35.6");
    host.set_var("WEATHER_LON", "139.7");
    let page = body(&host.call("GET", "/"));
    assert!(page.contains("&#60;script&#62;alert(1)&#60;/script&#62; &#38; co"));
    assert!(!page.contains("<script>alert"));
    assert!(page.contains("href=\"https://example.com/x?a=1&#38;b=2\""));
    assert!(page.contains("<h1 class=\"board-title\">Aimable&#39;s &#60;links&#62;</h1>"));
    assert!(page.contains("<p class=\"board-summary\">Mine</p>"));
    assert!(page.contains("<span class=\"weather-badge\" data-weather=\"fixed\">"));
    assert!(!page.contains("weather-badge-btn"));
}

#[test]
fn empty_board_and_fixture_dates() {
    let page = body(&TestHost::new().call("GET", "/"));
    assert!(page.contains("<p class=\"link-empty\">No links yet.</p>"));
    let page = body(&TestHost::with_fixture_data().call("GET", "/"));
    // Server dates are UTC: 2026-01-01 08:59:59.999999+09 is 31 Dec.
    assert!(page.contains("<time datetime=\"2025-12-31T23:59:59.999999Z\">31 Dec</time>"));
}

#[test]
fn admin_needs_the_owner() {
    let host = busy_host();
    let res = host.call("GET", "/admin");
    assert_eq!(res.status, 303);
    assert_eq!(res.header_value("location"), Some("/login?next=%2Fadmin"));
    let wrong = request("GET", "/admin").with_header("cookie", "bookmarks_session=nope");
    assert_eq!(host.send(&wrong).status, 303);
}

#[test]
fn admin_renders_for_the_owner() {
    let host = busy_host();
    let cookie = format!("theme=x; bookmarks_session={}", host.sign_in());
    let res = host.send(&request("GET", "/admin").with_header("cookie", &cookie));
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("cache-control"), Some("no-store"));
    let page = body(&res);
    let csrf = page_csrf(&page);
    assert_eq!(csrf.len(), 64);
    // Sign out is a form POST /logout with the session's CSRF token.
    assert!(page.contains("<form class=\"admin-signout\" method=\"post\" action=\"/logout\">"));
    assert!(page.contains("href=\"/admin/tokens\">Agent access</a>"));
    assert!(page.contains(&format!(
        "<input type=\"hidden\" name=\"csrf_token\" value=\"{csrf}\">"
    )));
    // The admin script's writes pass: cookie + X-CSRF-Token.
    let mut req = request("PATCH", "/api/v1/categories/12")
        .with_header("cookie", &cookie)
        .with_header("x-csrf-token", &csrf)
        .with_header("content-type", "application/json");
    req.body = br#"{"name":"Misc","slug":"misc"}"#.to_vec();
    assert_eq!(host.send(&req).status, 200);
    assert!(page.contains("Admin — <span data-link-count>7</span> links"));
    assert_eq!(count(&page, "<div class=\"admin-category-row\""), 12);
    assert!(page.contains(">example.com/6…</a>"));
    assert!(page.contains("<option value=\"tools\" selected>Tools &#38; Products</option>"));
}

#[test]
fn pages_answer_get_and_head_only() {
    let host = TestHost::new();
    assert_eq!(host.call("HEAD", "/").status, 200);
    let res = host.call("POST", "/");
    assert_eq!(res.status, 405);
    assert_eq!(res.header_value("allow"), Some("GET, HEAD"));
    assert_eq!(host.call("GET", "/nope").status, 404);
}

#[test]
fn board_head_points_agents_at_the_agent_surface() {
    let page = body(&TestHost::new().call("GET", "/"));
    let head = &page[..page.find("</head>").unwrap()];
    for tag in [
        r#"<link rel="alternate" type="text/plain" title="Guide for AI agents" href="/llms.txt">"#,
        r#"<link rel="service-desc" type="application/openapi+json" title="Bookmarks API (OpenAPI 3.1)" href="/api/v1/openapi.json">"#,
        r#"<link rel="alternate" type="application/json" title="UTCP manual" href="/utcp">"#,
        r#"<link rel="alternate" type="application/json" title="A2A agent card" href="/.well-known/agent-card.json">"#,
        r#"<link rel="mcp-server" href="/mcp">"#,
    ] {
        assert!(head.contains(tag), "{tag}");
    }
    // Every advertised document answers.
    let host = TestHost::new();
    for path in [
        "/llms.txt",
        "/api/v1/openapi.json",
        "/utcp",
        "/.well-known/agent-card.json",
    ] {
        assert_eq!(host.call("GET", path).status, 200, "{path}");
    }
}

#[test]
fn templates_match_web() {
    // The pre-paint script and the theme button use web/src/themes.ts's key
    // and default theme.
    let themes = read("web/src/themes.ts");
    let theme = read("crates/bookmarks-worker/src/pages/theme.rs");
    for (name, value) in [
        ("THEME_STORAGE_KEY", "bookmarks-theme"),
        ("DEFAULT_THEME_ID", "mobayilo"),
    ] {
        assert!(
            themes.contains(&format!("export const {name} = \"{value}\";")),
            "{name}"
        );
        assert!(theme.contains(&format!("\"{value}\"")), "{value}");
    }
    assert!(themes.contains("id: \"mobayilo\",\n    group: \"dark\",\n    label: \"mobayilo\","));
    // Every preloaded font is a file of web/public.
    let base = read("crates/bookmarks-worker/templates/base.html");
    let fonts: Vec<&str> = base.split("href=\"/fonts/").skip(1).collect();
    assert_eq!(fonts.len(), 4);
    for f in fonts {
        let file = &f[..f.find('"').unwrap()];
        assert!(
            std::path::Path::new(&format!("{ROOT}/web/public/fonts/{file}")).exists(),
            "{file}"
        );
        assert!(read("web/src/fonts.css").contains(file), "{file}");
    }
}

//! `/agents` (ticket 09): public, generated tool list, this site's URLs,
//! linked from the board footer (and from `/capture`: tests/capture.rs).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_tools::TOOLS;
use common::TestHost;

fn body(res: &bookmarks_worker::http::Response) -> String {
    String::from_utf8(res.body.clone()).unwrap()
}

#[test]
fn agents_page_is_public_and_lists_every_tool() {
    let host = TestHost::new();
    let res = host.call("GET", "/agents");
    assert_eq!(res.status, 200);
    assert_eq!(
        res.header_value("content-type"),
        Some("text/html; charset=utf-8")
    );
    let html = body(&res);
    assert!(html.contains("<title>Use with your AI · Bookmarks</title>"));
    for t in &TOOLS {
        assert!(html.contains(&format!(">{}</code>", t.name)), "{}", t.name);
    }
    // Every address is the request's own origin.
    assert!(html.contains("https://bookmarks.test/mcp"));
    assert!(html.contains("claude mcp add --transport http bookmarks https://bookmarks.test/mcp"));
    assert!(html.contains("&#34;url&#34;: &#34;https://bookmarks.test/mcp&#34;"));
    assert!(html.contains("https://bookmarks.test/utcp"));
    assert!(html.contains("href=\"/capture\""));
    assert!(html.contains("href=\"/admin/tokens\""));
    // The shared footer with the theme switcher.
    assert!(html.contains("class=\"theme-trigger\""));
    assert_eq!(host.call("POST", "/agents").status, 405);
}

#[test]
fn board_footer_links_to_agents() {
    let host = TestHost::new();
    let board = body(&host.call("GET", "/"));
    assert!(board.contains("<a href=\"/agents\" class=\"board-footer-link\""));
}

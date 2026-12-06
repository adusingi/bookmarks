use super::*;
use crate::http::Request;

fn req(method: &str, path: &str) -> Request {
    Request::new(
        method,
        format!("https://bookmarks.test{path}").parse().unwrap(),
    )
}

fn of(r: &Request) -> Option<(&'static str, &'static str)> {
    classify(r).map(|c| (c.surface.as_str(), c.tool))
}

#[test]
fn rest_routes_name_their_tool_and_surface() {
    assert_eq!(
        of(&req("GET", "/api/v1/bookmarks")),
        Some(("rest", "list_bookmarks"))
    );
    assert_eq!(
        of(&req("POST", "/api/v1/bookmarks")),
        Some(("rest", "save_bookmark"))
    );
    assert_eq!(
        of(&req("GET", "/api/v1/openapi.json")),
        Some(("rest", "openapi"))
    );
    assert_eq!(of(&req("GET", "/api/v1/nope")), Some(("rest", "unknown")));
    assert_eq!(of(&req("OPTIONS", "/api/v1/bookmarks")), None);
    let status = req("GET", "/api/v1/token").with_header(SURFACE_HEADER, "cli");
    assert_eq!(of(&status), Some(("cli", "get_token_info")));
    assert_eq!(of(&req("POST", "/api/v1/token")), Some(("rest", "unknown")));
    for (value, surface) in [
        ("utcp", "utcp"),
        ("CLI", "cli"),
        (" shortcut ", "shortcut"),
        ("ui", "ui"),
        ("mcp", "rest"),
        ("bookmarklet", "rest"),
        ("https://evil.example/?q=secret", "rest"),
    ] {
        let r = req("POST", "/api/v1/bookmarks").with_header(SURFACE_HEADER, value);
        assert_eq!(of(&r), Some((surface, "save_bookmark")), "{value}");
    }
    let admin = req("PATCH", "/api/v1/bookmarks/3").with_header("x-csrf-token", "t");
    assert_eq!(of(&admin), Some(("ui", "update_bookmark")));
}

#[test]
fn other_routes() {
    assert_eq!(of(&req("GET", "/api/weather")), Some(("legacy", "weather")));
    let badge = req("GET", "/api/weather").with_header(SURFACE_HEADER, "ui");
    assert_eq!(of(&badge), Some(("ui", "weather")));
    assert_eq!(
        of(&req("GET", "/api/resources")),
        Some(("legacy", "legacy_resources"))
    );
    assert_eq!(
        of(&req("POST", "/api/resources")),
        Some(("legacy", "legacy_gone"))
    );
    assert_eq!(of(&req("GET", "/utcp")), Some(("utcp", "manual")));
    assert_eq!(
        of(&req("GET", "/llms.txt")),
        Some(("discovery", "llms_txt"))
    );
    assert_eq!(
        of(&req("GET", "/.well-known/agent-card.json")),
        Some(("discovery", "agent_card"))
    );
    assert_eq!(
        of(&req("POST", "/save")),
        Some(("bookmarklet", "save_bookmark"))
    );
    assert_eq!(of(&req("GET", "/save")), Some(("bookmarklet", "save_form")));
    for path in [
        "/",
        "/admin",
        "/capture",
        "/agents",
        "/login",
        "/oauth/token",
        "/.well-known/mcp-registry-auth",
    ] {
        assert_eq!(of(&req("GET", path)), None, "{path}");
    }
    assert_eq!(of(&req("GET", "/mcp")), None);
}

fn mcp(body: &str) -> Option<(&'static str, &'static str)> {
    let mut r = req("POST", "/mcp");
    r.body = body.as_bytes().to_vec();
    of(&r)
}

#[test]
fn mcp_names_only_registry_tools_and_known_methods() {
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search_bookmarks","arguments":{"query":"private words"}}}"#;
    assert_eq!(mcp(call), Some(("mcp", "search_bookmarks")));
    let made_up = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"my secret"}}"#;
    assert_eq!(mcp(made_up), Some(("mcp", "unknown")));
    assert_eq!(
        mcp(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#),
        Some(("mcp", "tools/list"))
    );
    assert_eq!(
        mcp(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
        Some(("mcp", "notification"))
    );
    assert_eq!(
        mcp(r#"{"jsonrpc":"2.0","id":1,"method":"x/secret"}"#),
        Some(("mcp", "unknown"))
    );
    assert_eq!(mcp("not json"), Some(("mcp", "unknown")));
}

fn res(status: u16, body: &str) -> Response {
    Response::empty(status).with_body(body.as_bytes().to_vec())
}

#[test]
fn data_point_shape_and_outcome() {
    let rest = Call {
        surface: Surface::Rest,
        tool: "list_bookmarks",
    };
    let p = DataPoint::new(rest, &res(200, "{}"), 37);
    assert_eq!(p.index, "rest");
    assert_eq!(p.blobs, ["rest", "list_bookmarks", "ok"]);
    assert_eq!(p.doubles, [200.0, 37.0]);
    let limited = DataPoint::new(rest, &res(429, ""), -5);
    assert_eq!(limited.blobs[2], "error");
    assert_eq!(limited.doubles, [429.0, 0.0]);

    let m = Call {
        surface: Surface::Mcp,
        tool: "save_bookmark",
    };
    let tool_error = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[],"isError":true}}"#;
    assert_eq!(
        DataPoint::new(m, &res(200, tool_error), 1).blobs[2],
        "error"
    );
    let rpc_error = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"x"}}"#;
    assert_eq!(DataPoint::new(m, &res(200, rpc_error), 1).blobs[2], "error");
    let ok = r#"{"jsonrpc":"2.0","id":1,"result":{"content":[],"isError":false}}"#;
    assert_eq!(DataPoint::new(m, &res(200, ok), 1).blobs[2], "ok");
    assert_eq!(DataPoint::new(m, &res(202, ""), 1).blobs[2], "ok");
}

#[test]
fn surface_names_are_unique() {
    let names: std::collections::BTreeSet<_> = Surface::ALL.iter().map(|s| s.as_str()).collect();
    assert_eq!(names.len(), Surface::ALL.len());
}

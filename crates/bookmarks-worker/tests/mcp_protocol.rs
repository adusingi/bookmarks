//! `/mcp`: the JSON-RPC layer in both eras, transport rules and errors.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_tools::TOOLS;
use common::mcp::{call, legacy, modern, post};
use common::{TestHost, json as body_json, request};
use serde_json::{Value, json};

#[test]
fn legacy_handshake_ping_and_notifications() {
    let host = TestHost::new();
    let (status, v, res) = host.mcp(&legacy(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }),
    ));
    assert_eq!(status, 200);
    assert_eq!(v["id"], 1);
    assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(v["result"]["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(v["result"]["serverInfo"]["name"], "bookmarks");
    assert!(
        v["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("save_bookmark")
    );
    assert!(res.header_value("mcp-session-id").is_none(), "stateless");
    // An unknown version gets our newest legacy one.
    let (_, v, _) = host.mcp(&legacy(
        "initialize",
        json!({ "protocolVersion": "2099-01-01" }),
    ));
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");

    let (status, _, res) = host.mcp(&post(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    ));
    assert_eq!((status, res.body.is_empty()), (202, true));
    let (_, v, _) = host.mcp(&post(r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#));
    assert_eq!((&v["id"], &v["result"]), (&json!("p"), &json!({})));
}

#[test]
fn tools_list_in_both_eras() {
    let host = TestHost::new();
    let (status, v, _) = host.mcp(&legacy("tools/list", json!({})));
    assert_eq!(status, 200);
    let tools = v["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), TOOLS.len());
    let save = tools.iter().find(|t| t["name"] == "save_bookmark").unwrap();
    assert_eq!(save["inputSchema"]["required"], json!(["url"]));
    assert_eq!(save["annotations"]["readOnlyHint"], false);
    assert!(
        v["result"].get("resultType").is_none(),
        "legacy has no resultType"
    );

    let (status, v, _) = host.mcp(&modern("tools/list", json!({})));
    assert_eq!(status, 200);
    assert_eq!(v["result"]["resultType"], "complete");
    assert_eq!(v["result"]["ttlMs"], 3_600_000);
    assert_eq!(
        v["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "bookmarks"
    );
    let (_, v, _) = host.mcp(&modern("server/discover", json!({})));
    assert_eq!(v["result"]["supportedVersions"][0], "2026-07-28");
}

#[test]
fn public_tools_match_rest() {
    let host = TestHost::with_fixture_data();
    let (status, v, _) = host.mcp(&call(
        "search_bookmarks",
        json!({ "q": "rust", "limit": 5 }),
    ));
    assert_eq!(status, 200);
    let result = &v["result"];
    assert!(result.get("isError").is_none());
    let rest = body_json(&host.call("GET", "/api/v1/search?q=rust&limit=5"));
    assert_eq!(result["structuredContent"], rest["data"]);
    let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, rest["data"]);

    // Modern call: same data, resultType, headers checked.
    let (status, v, _) = host.mcp(&modern(
        "tools/call",
        json!({ "name": "list_categories", "arguments": {} }),
    ));
    assert_eq!(status, 200);
    assert_eq!(v["result"]["resultType"], "complete");
    assert!(v["result"]["structuredContent"]["categories"].is_array());

    // export_okf returns the files as JSON.
    let (_, v, _) = host.mcp(&call("export_okf", json!({})));
    assert_eq!(
        v["result"]["structuredContent"]["files"][0]["path"],
        "index.md"
    );
}

#[test]
fn tool_errors_are_results_the_model_can_fix() {
    let host = TestHost::new();
    for (name, args, code) in [
        (
            "search_bookmarks",
            json!({ "q": "x", "nope": 1 }),
            "invalid_request",
        ),
        ("search_bookmarks", json!({}), "invalid_request"),
        ("get_bookmark", json!({ "id": 999 }), "not_found"),
    ] {
        let (status, v, _) = host.mcp(&call(name, args));
        assert_eq!(status, 200, "{name}");
        assert_eq!(v["result"]["isError"], true, "{name}");
        let text = v["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with(code), "{name}: {text}");
        assert!(v["result"].get("structuredContent").is_none());
    }
}

fn error(host: &TestHost, req: &bookmarks_worker::http::Request) -> (u16, Value) {
    let (status, v, _) = host.mcp(req);
    assert_eq!(v["jsonrpc"], "2.0", "{v}");
    (status, v)
}

#[test]
fn json_rpc_errors() {
    let host = TestHost::new();
    let (status, v) = error(&host, &post("{not json"));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32700)));
    assert!(v.get("id").is_none());
    let (status, v) = error(
        &host,
        &post(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32600)));
    assert!(v["error"]["message"].as_str().unwrap().contains("Batches"));
    let (_, v) = error(&host, &post(r#"{"id":1,"method":"ping"}"#));
    assert_eq!(v["error"]["code"], -32600);
    let (_, v) = error(
        &host,
        &post(r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#),
    );
    assert_eq!(v["error"]["code"], -32600);

    // Unknown method: 200 for legacy SDKs, 404 in the modern era.
    let (status, v) = error(&host, &legacy("resources/list", json!({})));
    assert_eq!(
        (status, &v["error"]["code"], &v["id"]),
        (200, &json!(-32601), &json!(1))
    );
    let (status, v) = error(&host, &modern("prompts/list", json!({})));
    assert_eq!((status, &v["error"]["code"]), (404, &json!(-32601)));
    // initialize is legacy only.
    let (status, _) = error(&host, &modern("initialize", json!({})));
    assert_eq!(status, 404);

    // Unknown tool and invalid params.
    let (_, v) = error(&host, &call("drop_tables", json!({})));
    assert_eq!(v["error"]["code"], -32602);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("search_bookmarks")
    );
    let (_, v) = error(
        &host,
        &legacy(
            "tools/call",
            json!({ "name": "search_bookmarks", "arguments": [1] }),
        ),
    );
    assert_eq!(v["error"]["code"], -32602);
    let (_, v) = error(&host, &legacy("tools/call", json!({})));
    assert_eq!(v["error"]["code"], -32602);
    let (_, v) = error(
        &host,
        &post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":[1]}"#),
    );
    assert_eq!((&v["error"]["code"], &v["id"]), (&json!(-32602), &json!(3)));
    let (status, v) = error(&host, &modern("tools/call", json!({ "name": "nope" })));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
}

#[test]
fn modern_header_rules() {
    let host = TestHost::new();
    let req = modern(
        "tools/call",
        json!({ "name": "list_categories", "arguments": {} }),
    );
    let mut wrong = req.clone();
    wrong.headers.retain(|(k, _)| k != "mcp-name");
    let (status, v) = error(&host, &wrong.with_header("Mcp-Name", "search_bookmarks"));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32020)));
    let mut missing = req.clone();
    missing.headers.retain(|(k, _)| k != "mcp-method");
    assert_eq!(error(&host, &missing).1["error"]["code"], -32020);
    // Base64 form of Mcp-Name is decoded before comparing.
    let mut b64 = req.clone();
    b64.headers.retain(|(k, _)| k != "mcp-name");
    let ok = host.mcp(&b64.with_header("Mcp-Name", "=?base64?bGlzdF9jYXRlZ29yaWVz?="));
    assert_eq!(ok.0, 200);

    let unsupported = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .with_header("MCP-Protocol-Version", "2099-01-01");
    let (status, v) = error(&host, &unsupported);
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(v["error"]["data"]["supported"][0], "2026-07-28");
    let no_meta = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .with_header("MCP-Protocol-Version", "2026-07-28");
    let (status, v) = error(&host, &no_meta);
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
    // A legacy header without _meta is fine.
    let old = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .with_header("MCP-Protocol-Version", "2025-06-18");
    assert_eq!(host.mcp(&old).0, 200);
}

#[test]
fn transport_rules() {
    let host = TestHost::new();
    for method in ["GET", "DELETE", "PUT"] {
        let res = host.call(method, "/mcp");
        assert_eq!(res.status, 405, "{method}");
        assert_eq!(res.header_value("allow"), Some("POST, OPTIONS"));
    }
    let pre = host.send(&request("OPTIONS", "/mcp").with_header("origin", "http://localhost:6274"));
    assert_eq!(pre.status, 204);
    let allowed = pre.header_value("access-control-allow-headers").unwrap();
    for h in ["Authorization", "MCP-Protocol-Version", "Mcp-Session-Id"] {
        assert!(allowed.contains(h), "{h}");
    }
    assert_eq!(
        pre.header_value("access-control-allow-origin"),
        Some("http://localhost:6274")
    );

    // Origin check (DNS rebinding): 403 for a foreign browser origin.
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let res = host.send(&post(ping).with_header("origin", "https://evil.example"));
    assert_eq!(res.status, 403);
    assert!(res.header_value("access-control-allow-origin").is_none());
    for ok in ["https://bookmarks.test", "http://127.0.0.1:6274"] {
        let res = host.send(&post(ping).with_header("origin", ok));
        assert_eq!(res.status, 200, "{ok}");
        assert_eq!(
            res.header_value("access-control-expose-headers"),
            Some("WWW-Authenticate")
        );
    }
    host.set_var(
        "MCP_ALLOWED_ORIGINS",
        "https://a.example, https://evil.example",
    );
    assert_eq!(
        host.send(&post(ping).with_header("origin", "https://evil.example"))
            .status,
        200
    );
    // No Origin (a server-side agent): open CORS.
    let res = host.send(&post(ping));
    assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));

    let mut big = post(ping);
    big.body = vec![b' '; 64 * 1024 + 1];
    assert_eq!(host.send(&big).status, 413);

    host.allow.set(false);
    let (status, v, res) = host.mcp(&post(ping));
    assert_eq!((status, &v["error"]["code"]), (429, &json!(-31429)));
    assert_eq!(res.header_value("retry-after"), Some("60"));
}

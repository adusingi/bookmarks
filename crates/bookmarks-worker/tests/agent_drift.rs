//! No drift in what the Worker serves (map decision D7): the REST router,
//! `/api/v1/openapi.json`, `/utcp`, MCP `tools/list` and the A2A card list
//! the registry's tools with the same input schemas. The schema-by-schema
//! comparison of the views is `crates/bookmarks-tools/tests/drift.rs`; this
//! test proves the served documents are those views, on the request's
//! origin, and that every REST route answers.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_tools::agents::{agent_card, mcp_tool, utcp_manual};
use bookmarks_tools::{TOOLS, openapi};
use common::mcp::legacy;
use common::{TestHost, json as body_json, request};
use serde_json::{Value, json};

const ORIGIN: &str = "https://bookmarks.test";

#[test]
fn served_documents_are_the_registry_views() {
    let host = TestHost::new();
    let (_, v, _) = host.mcp(&legacy("tools/list", json!({})));
    let served: Vec<Value> = v["result"]["tools"].as_array().unwrap().clone();
    let want: Vec<Value> = TOOLS.iter().map(mcp_tool).collect();
    assert_eq!(served, want, "MCP tools/list");
    assert_eq!(body_json(&host.call("GET", "/utcp")), utcp_manual(ORIGIN));
    assert_eq!(
        body_json(&host.call("GET", "/.well-known/agent-card.json")),
        agent_card(ORIGIN)
    );
    assert_eq!(
        body_json(&host.call("GET", "/api/v1/openapi.json")),
        openapi(ORIGIN)
    );
    // Same names everywhere, and every UTCP input schema matches MCP's for
    // body tools (the tools-crate test covers every tool and view).
    let utcp = utcp_manual(ORIGIN);
    let card = agent_card(ORIGIN);
    for (i, t) in TOOLS.iter().enumerate() {
        assert_eq!(served[i]["name"], t.name);
        assert_eq!(utcp["tools"][i]["name"], t.name);
        assert_eq!(card["skills"][i]["id"], t.name);
        assert_eq!(served[i]["inputSchema"], t.input_schema().to_value());
    }
}

#[test]
fn every_rest_route_of_the_utcp_manual_answers() {
    let host = TestHost::with_fixture_data();
    let utcp = utcp_manual(ORIGIN);
    for (i, t) in TOOLS.iter().enumerate() {
        let tpl = &utcp["tools"][i]["tool_call_template"];
        let url = tpl["url"].as_str().unwrap();
        let path = url.strip_prefix(ORIGIN).unwrap().replace("{id}", "999999");
        assert_eq!(tpl["http_method"], t.rest.method.as_str());
        let mut req = request(t.rest.method.as_str(), &path);
        for (k, v) in tpl["headers"].as_object().unwrap() {
            req = req.with_header(k, v.as_str().unwrap());
        }
        if tpl.get("auth").is_some() {
            req = req.with_header("authorization", &format!("Bearer {}", host.token));
        }
        let res = host.send(&req);
        // Routed (no 405), authorised (no 401/403), and JSON.
        assert!(
            ![401, 403, 405].contains(&res.status),
            "{} {path}: {}",
            t.name,
            res.status
        );
        assert_eq!(
            res.header_value("content-type"),
            Some("application/json"),
            "{}",
            t.name
        );
    }
}

#[test]
fn discovery_documents() {
    let host = TestHost::new();
    for (path, kind) in [
        ("/utcp", "application/json"),
        ("/.well-known/agent-card.json", "application/json"),
        ("/llms.txt", "text/plain; charset=utf-8"),
    ] {
        let res = host.call("GET", path);
        assert_eq!(res.status, 200, "{path}");
        assert_eq!(res.header_value("content-type"), Some(kind));
        assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
        assert_eq!(host.call("OPTIONS", path).status, 204);
        assert_eq!(host.call("POST", path).status, 405);
    }
    let text = String::from_utf8(host.call("GET", "/llms.txt").body).unwrap();
    assert!(text.contains("https://bookmarks.test/mcp"));
    host.allow.set(false);
    assert_eq!(host.call("GET", "/utcp").status, 429);
}

#[test]
fn export_okf_answers_json_when_asked() {
    let host = TestHost::with_fixture_data();
    let zip = host.call("GET", "/api/v1/export/okf");
    assert_eq!(zip.header_value("content-type"), Some("application/zip"));
    let json_req = request("GET", "/api/v1/export/okf").with_header("accept", "application/json");
    let res = host.send(&json_req);
    assert_eq!(res.header_value("content-type"), Some("application/json"));
    assert_eq!(body_json(&res)["data"]["files"][0]["path"], "index.md");
}

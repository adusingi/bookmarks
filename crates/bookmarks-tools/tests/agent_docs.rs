//! Shape of the agent documents: the UTCP manual, the A2A card, the MCP
//! tool definitions and `/llms.txt`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bookmarks_tools::agents::{
    PROTOCOL_VERSIONS, SURFACE_HEADER, UTCP_VERSION, agent_card, llms_txt, mcp_tool, nest_schema,
    utcp_manual,
};
use bookmarks_tools::tool;
use serde_json::{Value, json};

const ORIGIN: &str = "https://bookmarks.example";

fn utcp_tool(manual: &Value, name: &str) -> Value {
    let tools = manual["tools"].as_array().unwrap();
    tools.iter().find(|t| t["name"] == name).unwrap().clone()
}

#[test]
fn utcp_manual_shape() {
    let m = utcp_manual(ORIGIN);
    assert_eq!(m["utcp_version"], UTCP_VERSION);
    assert_eq!(
        m.as_object().map(serde_json::Map::len),
        Some(3),
        "strict top level"
    );

    let search = utcp_tool(&m, "search_bookmarks");
    let tpl = &search["tool_call_template"];
    assert_eq!(tpl["call_template_type"], "http");
    assert_eq!(tpl["url"], "https://bookmarks.example/api/v1/search");
    assert_eq!(tpl["http_method"], "GET");
    assert_eq!(tpl["headers"][SURFACE_HEADER], "utcp");
    assert!(tpl.get("auth").is_none() && tpl.get("body_field").is_none());
    assert_eq!(search["inputs"]["required"], json!(["q"]));
    assert_eq!(search["inputs"]["properties"]["limit"]["type"], "integer");
    assert_eq!(search["outputs"]["properties"]["success"]["const"], true);

    let save = utcp_tool(&m, "save_bookmark");
    let tpl = &save["tool_call_template"];
    assert_eq!(
        (&tpl["http_method"], &tpl["body_field"]),
        (&json!("POST"), &json!("body"))
    );
    assert_eq!(tpl["auth"]["auth_type"], "api_key");
    assert_eq!(tpl["auth"]["var_name"], "Authorization");
    assert_eq!(tpl["auth"]["api_key"], "Bearer ${BOOKMARKS_TOKEN}");
    assert_eq!(save["inputs"]["required"], json!(["body"]));
    assert_eq!(
        save["inputs"]["properties"]["body"]["required"],
        json!(["url"])
    );

    let update = utcp_tool(&m, "update_bookmark");
    let tpl = &update["tool_call_template"];
    assert_eq!(
        tpl["url"],
        "https://bookmarks.example/api/v1/bookmarks/{id}"
    );
    assert_eq!(tpl["http_method"], "PATCH");
    assert_eq!(update["inputs"]["required"], json!(["id", "body"]));
    assert!(
        update["inputs"]["properties"]["body"]["properties"]
            .get("id")
            .is_none()
    );

    let export = utcp_tool(&m, "export_okf");
    assert_eq!(
        export["tool_call_template"]["headers"]["Accept"],
        "application/json"
    );
    // Output refs point into the outer root.
    let get = utcp_tool(&m, "get_bookmark");
    assert!(get["outputs"]["properties"]["data"].is_object());

    // No nulls (the TypeScript client rejects them); `$` only in the auth
    // variable of write tools (clients substitute `$VAR` in templates).
    let text = m.to_string();
    assert!(!text.contains(":null"));
    for t in m["tools"].as_array().unwrap() {
        let mut tpl = t["tool_call_template"].clone();
        if let Some(o) = tpl.as_object_mut() {
            o.remove("auth");
        }
        assert!(!tpl.to_string().contains('$'), "{}", t["name"]);
    }
}

#[test]
fn agent_card_has_the_required_fields() {
    let card = agent_card(ORIGIN);
    for field in [
        "name",
        "description",
        "supportedInterfaces",
        "version",
        "capabilities",
        "defaultInputModes",
        "defaultOutputModes",
        "skills",
    ] {
        assert!(card.get(field).is_some(), "{field}");
    }
    for skill in card["skills"].as_array().unwrap() {
        for field in ["id", "name", "description", "tags"] {
            assert!(skill.get(field).is_some(), "{field}");
        }
    }
    let ext = &card["capabilities"]["extensions"];
    assert_eq!(ext[0]["params"]["url"], "https://bookmarks.example/mcp");
    assert_eq!(
        ext[0]["params"]["protocolVersions"],
        json!(PROTOCOL_VERSIONS)
    );
    assert_eq!(ext[1]["params"]["url"], "https://bookmarks.example/utcp");
    assert_eq!(
        ext[2]["params"]["url"],
        "https://bookmarks.example/api/v1/openapi.json"
    );
    let flow =
        &card["securitySchemes"]["oauth"]["oauth2SecurityScheme"]["flows"]["authorizationCode"];
    assert_eq!(flow["tokenUrl"], "https://bookmarks.example/oauth/token");
    assert_eq!(flow["pkceRequired"], true);
}

#[test]
fn mcp_tool_hints() {
    let delete = mcp_tool(tool("delete_bookmark").unwrap());
    assert_eq!(delete["annotations"]["destructiveHint"], true);
    assert_eq!(delete["annotations"]["readOnlyHint"], false);
    let search = mcp_tool(tool("search_bookmarks").unwrap());
    assert_eq!(search["annotations"]["readOnlyHint"], true);
    assert_eq!(search["inputSchema"]["type"], "object");
    assert_eq!(search["outputSchema"]["type"], "object");
    let save = mcp_tool(tool("save_bookmark").unwrap());
    assert_eq!(save["annotations"]["openWorldHint"], true);
}

#[test]
fn llms_txt_lists_interfaces_and_examples() {
    let text = llms_txt(ORIGIN);
    assert!(text.starts_with("# Bookmarks\n\n> "));
    assert!(text.contains("https://bookmarks.example/mcp"));
    assert!(text.contains("https://bookmarks.example/utcp"));
    assert!(
        text.contains("claude mcp add --transport http bookmarks https://bookmarks.example/mcp")
    );
    assert!(text.contains(
        "curl -s 'https://bookmarks.example/api/v1/search?q=cloudflare&category=technology&limit=20&offset=0'"
    ));
    assert!(text.contains(
        "curl -s -X PATCH 'https://bookmarks.example/api/v1/bookmarks/42' -H \"Authorization: Bearer ${BOOKMARKS_TOKEN}\""
    ));
    assert!(text.contains("curl -s 'https://bookmarks.example/api/v1/bookmarks/42'"));
    assert!(!text.contains(":null") && !text.contains(": null}"));
}

#[test]
fn nesting_keeps_refs_valid() {
    let t = tool("list_bookmarks").unwrap();
    let schema = t.output_schema().to_value();
    let v = nest_schema(
        &schema,
        |s| json!({ "type": "object", "properties": { "data": s } }),
    );
    assert!(v["$defs"].is_object());
    assert!(v["properties"]["data"].get("$defs").is_none());
    assert!(v["properties"]["data"].get("$schema").is_none());
    let text = v.to_string();
    for part in text.split("\"$ref\":\"#/").skip(1) {
        let pointer = part.split('"').next().unwrap_or_default();
        assert!(v.pointer(&format!("/{pointer}")).is_some(), "{pointer}");
    }
}

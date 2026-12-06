//! No drift (map decision D7): OpenAPI, UTCP, the MCP tool definitions and
//! the A2A card list exactly the registry's tools, in the same order, with
//! the same input schemas once `$ref`s are resolved. The Worker's own
//! drift test (`crates/bookmarks-worker/tests/agent_drift.rs`) checks that
//! the served documents and the REST router match these.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bookmarks_tools::agents::{agent_card, llms_txt, mcp_tool, utcp_manual};
use bookmarks_tools::{EXTRA_ROUTES, ParamKind, RestInput, Scope, TOOLS, openapi};
use serde_json::{Value, json};

const ORIGIN: &str = "https://bookmarks.example";

/// `schema` with every `$ref` (into `root`) replaced by its target, and
/// without `$schema`, `$defs` and `title`, so schemas from different
/// documents compare.
fn resolve(schema: &Value, root: &Value) -> Value {
    let mut v = resolve_refs(schema, root);
    if let Some(map) = v.as_object_mut() {
        map.remove("title");
    }
    v
}

fn resolve_refs(schema: &Value, root: &Value) -> Value {
    match schema {
        Value::Object(map) => {
            if let Some(Value::String(r)) = map.get("$ref") {
                let target = root
                    .pointer(r.trim_start_matches('#'))
                    .unwrap_or(&Value::Null);
                assert!(!target.is_null(), "dangling {r}");
                return resolve_refs(target, root);
            }
            map.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "$schema" | "$defs"))
                .map(|(k, v)| (k.clone(), resolve_refs(v, root)))
                .collect()
        }
        Value::Array(items) => items.iter().map(|v| resolve_refs(v, root)).collect(),
        other => other.clone(),
    }
}

fn names(items: &Value, key: &str) -> Vec<String> {
    let items = items.as_array().unwrap();
    items
        .iter()
        .map(|t| t[key].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_view_lists_the_same_tools() {
    let want: Vec<String> = TOOLS.iter().map(|t| t.name.to_owned()).collect();
    let mcp = Value::Array(TOOLS.iter().map(mcp_tool).collect());
    assert_eq!(names(&mcp, "name"), want);
    assert_eq!(names(&utcp_manual(ORIGIN)["tools"], "name"), want);
    assert_eq!(names(&agent_card(ORIGIN)["skills"], "id"), want);
    let doc = openapi(ORIGIN);
    let mut ops: Vec<String> = Vec::new();
    for item in doc["paths"].as_object().unwrap().values() {
        for op in item.as_object().unwrap().values() {
            ops.push(op["operationId"].as_str().unwrap().to_owned());
        }
    }
    ops.sort();
    // Plus exactly the listed non-tool routes (EXTRA_ROUTES).
    let mut sorted = want.clone();
    sorted.extend(EXTRA_ROUTES.iter().map(|r| r.operation_id.to_owned()));
    sorted.sort();
    assert_eq!(ops, sorted);
    let guide = llms_txt(ORIGIN);
    for name in &want {
        assert!(guide.contains(&format!("### {name}\n")), "{name}");
    }
}

#[test]
fn every_view_has_the_same_input_schema() {
    let utcp = utcp_manual(ORIGIN);
    let doc = openapi(ORIGIN);
    for (i, t) in TOOLS.iter().enumerate() {
        let root = t.input_schema().to_value();
        let mcp = mcp_tool(t);
        let mcp_input = resolve(&mcp["inputSchema"], &mcp["inputSchema"]);
        assert_eq!(mcp_input, resolve(&root, &root), "{} MCP", t.name);

        let op = &doc["paths"][t.rest.path][t.rest.method.as_str().to_ascii_lowercase()];
        let params = op["parameters"].as_array().cloned().unwrap_or_default();
        let inputs = &utcp["tools"][i]["inputs"];
        let props = inputs["properties"].as_object().unwrap();
        let required = inputs["required"].as_array().unwrap();
        // REST parameters (path and query) are UTCP arguments with the same
        // schema, text and required flag, and fields of the tool input.
        for p in &params {
            let name = p["name"].as_str().unwrap();
            let arg = &props[name];
            assert_eq!(arg["type"], p["schema"]["type"], "{} {name}", t.name);
            assert_eq!(arg["description"], p["description"], "{} {name}", t.name);
            assert_eq!(
                json!(required.contains(&p["name"])),
                p["required"],
                "{name}"
            );
            assert!(
                mcp_input["properties"].get(name).is_some(),
                "{} {name}",
                t.name
            );
        }
        match t.rest.input {
            RestInput::JsonBody => {
                let body = &op["requestBody"]["content"]["application/json"]["schema"];
                let body = resolve(body, &doc);
                assert_eq!(resolve(&props["body"], inputs), body, "{} UTCP", t.name);
                // The input = the body + the path parameters.
                let mut joined = body.clone();
                for p in t.rest.path_params {
                    let field = &mcp_input["properties"][p.name];
                    joined["properties"][p.name] = field.clone();
                }
                let fields = |v: &Value| -> Vec<String> {
                    let mut k: Vec<String> = v["properties"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .cloned()
                        .collect();
                    k.sort();
                    k
                };
                assert_eq!(fields(&joined), fields(&mcp_input), "{}", t.name);
                assert_eq!(props.len(), params.len() + 1, "{}", t.name);
            }
            RestInput::Query(query) => {
                assert_eq!(props.len(), params.len(), "{}", t.name);
                // Every input field is reachable from the query or the path
                // (an id-or-slug segment fills `id` or `slug`).
                let none = serde_json::Map::new();
                let fields = mcp_input["properties"].as_object().unwrap_or(&none);
                for field in fields.keys() {
                    let by_param = query.iter().chain(t.rest.path_params).any(|p| {
                        p.name == field
                            || (p.kind == ParamKind::IdOrSlug && (field == "id" || field == "slug"))
                    });
                    assert!(by_param, "{}: {field} has no REST parameter", t.name);
                }
            }
        }
    }
}

#[test]
fn write_tools_declare_auth_everywhere() {
    let utcp = utcp_manual(ORIGIN);
    let card = agent_card(ORIGIN);
    let doc = openapi(ORIGIN);
    for (i, t) in TOOLS.iter().enumerate() {
        let write = t.scope == Scope::Write;
        let tpl = &utcp["tools"][i]["tool_call_template"];
        assert_eq!(tpl.get("auth").is_some(), write, "{} UTCP", t.name);
        let skill = &card["skills"][i];
        assert_eq!(
            skill.get("securityRequirements").is_some(),
            write,
            "{} card",
            t.name
        );
        let op = &doc["paths"][t.rest.path][t.rest.method.as_str().to_ascii_lowercase()];
        assert_eq!(op.get("security").is_some(), write, "{} OpenAPI", t.name);
        let mcp = mcp_tool(t);
        assert_eq!(
            mcp["annotations"]["readOnlyHint"],
            json!(!write),
            "{} MCP",
            t.name
        );
    }
}

//! The UTCP manual (`GET /utcp`), UTCP 1.x as the python-utcp (utcp 1.2,
//! utcp-http 1.1) and typescript-utcp clients read it.
//!
//! Every tool's `tool_call_template` is `http` and points at its REST route
//! on the origin the manual was fetched from, so a UTCP agent calls
//! `/api/v1` directly:
//!
//! - `{id}` path segments are filled from the argument of the same name
//!   (the clients substitute `{name}` in the URL and URL-encode it).
//! - `GET` and `DELETE` tools: the other arguments are query parameters.
//! - `POST` and `PATCH` tools: the argument `body` (`body_field`) is the
//!   JSON body; its schema is the tool's input without the path parameters.
//! - Every call sends [`SURFACE_HEADER`]`: utcp`, so usage metrics (ticket
//!   09) can tell UTCP calls from other REST calls.
//! - Write tools declare `api_key` auth in the `Authorization` header with
//!   the value `Bearer ${BOOKMARKS_TOKEN}`: the client fills in its variable
//!   [`TOKEN_VARIABLE`] (python-utcp namespaces it by manual name:
//!   `bookmarks_BOOKMARKS_TOKEN`). Read tools need no variable.
//!
//! `outputs` is the REST success envelope `{ "success": true, "data": … }`.
//! The TypeScript client rejects unknown keys and `null` values, so the
//! manual has only fields both clients know and leaves out empty ones.

use serde_json::{Map, Value, json};

use super::{SERVICE_VERSION, nest_schema};
use crate::TOOLS;
use crate::def::{Param, ParamKind, RestInput, RestOutput, Scope, ToolDef};
use crate::openapi::{body_schema_root, param_schema};

/// The UTCP specification version the manual follows.
pub const UTCP_VERSION: &str = "1.0.0";
/// Name of the call templates (the manual name clients use by default).
pub const UTCP_MANUAL_NAME: &str = "bookmarks";
/// The header that marks a REST call as made through UTCP.
pub const SURFACE_HEADER: &str = "X-Bookmarks-Surface";
/// The client variable that holds the owner's personal access token.
pub const TOKEN_VARIABLE: &str = "BOOKMARKS_TOKEN";
/// The call-template argument that carries a JSON body.
const BODY_FIELD: &str = "body";

/// The UTCP manual, with tool URLs on `origin`.
#[must_use]
pub fn utcp_manual(origin: &str) -> Value {
    let tools: Vec<Value> = TOOLS.iter().map(|t| tool(t, origin)).collect();
    json!({
        "utcp_version": UTCP_VERSION,
        "manual_version": SERVICE_VERSION,
        "tools": tools,
    })
}

fn tool(t: &ToolDef, origin: &str) -> Value {
    let mut headers = json!({ SURFACE_HEADER: "utcp" });
    if t.rest.output == RestOutput::Zip {
        // The REST route sends a zip unless JSON is asked for.
        headers["Accept"] = json!("application/json");
    }
    let mut template = json!({
        "call_template_type": "http",
        "name": UTCP_MANUAL_NAME,
        "url": format!("{origin}{}", t.rest.path),
        "http_method": t.rest.method.as_str(),
        "headers": headers,
    });
    if t.scope == Scope::Write {
        template["auth"] = json!({
            "auth_type": "api_key",
            "api_key": format!("Bearer ${{{TOKEN_VARIABLE}}}"),
            "var_name": "Authorization",
            "location": "header",
        });
    }
    let mut properties = Map::new();
    let mut required: Vec<&str> = Vec::new();
    for p in t.rest.path_params {
        properties.insert(p.name.into(), param(p));
        required.push(p.name);
    }
    let inputs = match t.rest.input {
        RestInput::Query(params) => {
            for p in params {
                properties.insert(p.name.into(), param(p));
                if p.required {
                    required.push(p.name);
                }
            }
            object(properties, &required)
        }
        RestInput::JsonBody => {
            template["content_type"] = json!("application/json");
            template["body_field"] = json!(BODY_FIELD);
            required.push(BODY_FIELD);
            nest_schema(&body_schema_root(t), |body| {
                properties.insert(BODY_FIELD.into(), body);
                object(properties, &required)
            })
        }
    };
    let outputs = nest_schema(t.output_schema().as_value(), |data| {
        json!({
            "type": "object",
            "properties": { "success": { "const": true }, "data": data },
            "required": ["success", "data"],
        })
    });
    json!({
        "name": t.name,
        "description": t.description,
        "inputs": inputs,
        "outputs": outputs,
        "tags": t.tags,
        "tool_call_template": template,
    })
}

fn object(properties: Map<String, Value>, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// A path or query parameter as an input property (same type, text and
/// example as in OpenAPI).
fn param(p: &Param) -> Value {
    let mut schema = param_schema(p.kind);
    schema["description"] = json!(p.description);
    let example = match p.kind {
        ParamKind::Integer => p
            .example
            .parse::<u64>()
            .map_or_else(|_| json!(p.example), |n| json!(n)),
        ParamKind::Text | ParamKind::IdOrSlug => json!(p.example),
    };
    schema["examples"] = json!([example]);
    schema
}

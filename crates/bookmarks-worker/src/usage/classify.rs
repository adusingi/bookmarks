//! Which surface and tool a request is, from its route and one header.
//!
//! - `/api/v1/*`: the tool of the REST route (`openapi` for the OpenAPI
//!   document; the operation id of an [`EXTRA_ROUTES`] route, such as
//!   `get_token_info`). The surface is the `X-Bookmarks-Surface` header
//!   when it is `utcp`, `cli`, `shortcut` or `ui`; a session call with
//!   `X-CSRF-Token` (the admin) is `ui`; anything else is `rest`.
//! - The old `/api/*` routes: `ui` with the header (the board's weather
//!   badge and location picker send it), else `legacy`.
//! - `POST /mcp`: `mcp`; the tool of `tools/call`, or the method name.
//! - `GET /utcp`: `utcp` / `manual`. The agent card and `/llms.txt`:
//!   `discovery`.
//! - `/save`: `bookmarklet`; `POST` is `save_bookmark`, `GET` is `save_form`.
//!
//! Everything else (pages, sign-in, OAuth, preflights) is not counted.

use bookmarks_tools::EXTRA_ROUTES;
use bookmarks_tools::agents::{AGENT_CARD_PATH, LLMS_PATH, MCP_PATH, OPENAPI_PATH, UTCP_PATH};
use bookmarks_tools::rest::{Route, route};
use serde::Deserialize;

use super::{Call, Surface};
use crate::http::Request;
use crate::{api, legacy, pages};

/// The header a client sends to name its surface (case-insensitive value).
pub const SURFACE_HEADER: &str = bookmarks_tools::agents::SURFACE_HEADER;

/// The call `req` is, or `None` when it is not counted.
#[must_use]
pub fn classify(req: &Request) -> Option<Call> {
    if req.method == "OPTIONS" {
        return None;
    }
    let path = req.url.path();
    let call = |surface, tool| Some(Call { surface, tool });
    if path == api::PREFIX || path.starts_with("/api/v1/") {
        let tool = if path == OPENAPI_PATH {
            "openapi"
        } else {
            match route(&req.method, path) {
                Route::Tool(t, _) => t.name,
                // A documented non-tool route (`GET /api/v1/token` is
                // `get_token_info`): its OpenAPI operation id.
                _ => EXTRA_ROUTES
                    .iter()
                    .find(|r| r.path == path && r.method == req.method)
                    .map_or("unknown", |r| r.operation_id),
            }
        };
        return call(api_surface(req), tool);
    }
    if legacy::is_legacy(path) {
        let surface = if declared(req) == Some(Surface::Ui) {
            Surface::Ui
        } else {
            Surface::Legacy
        };
        return call(surface, legacy_tool(&req.method, path));
    }
    match path {
        MCP_PATH if req.method == "POST" => call(Surface::Mcp, mcp_tool(&req.body)),
        UTCP_PATH => call(Surface::Utcp, "manual"),
        AGENT_CARD_PATH => call(Surface::Discovery, "agent_card"),
        LLMS_PATH => call(Surface::Discovery, "llms_txt"),
        pages::save::PATH if req.method == "POST" => call(Surface::Bookmarklet, "save_bookmark"),
        pages::save::PATH => call(Surface::Bookmarklet, "save_form"),
        _ => None,
    }
}

/// The surface named by [`SURFACE_HEADER`], when it is one a REST caller
/// may claim.
fn declared(req: &Request) -> Option<Surface> {
    let value = req.header(SURFACE_HEADER)?.trim();
    [Surface::Utcp, Surface::Cli, Surface::Shortcut, Surface::Ui]
        .into_iter()
        .find(|s| value.eq_ignore_ascii_case(s.as_str()))
}

fn api_surface(req: &Request) -> Surface {
    declared(req).unwrap_or_else(|| {
        if req.header("x-csrf-token").is_some() {
            Surface::Ui
        } else {
            Surface::Rest
        }
    })
}

/// The old read routes by name; their retired writes are `legacy_gone`.
fn legacy_tool(method: &str, path: &str) -> &'static str {
    if !matches!(method, "GET" | "HEAD") {
        return "legacy_gone";
    }
    match path {
        "/api/resources" => "legacy_resources",
        "/api/categories" => "legacy_categories",
        "/api/weather" => "weather",
        "/api/location" => "location",
        _ => "legacy_gone",
    }
}

/// The JSON-RPC fields that name the call; the rest is skipped.
#[derive(Deserialize)]
struct RpcCall {
    method: String,
    #[serde(default)]
    params: Option<RpcParams>,
}

#[derive(Deserialize)]
struct RpcParams {
    #[serde(default)]
    name: Option<serde_json::Value>,
}

/// MCP methods counted by name.
const MCP_METHODS: [&str; 5] = [
    "initialize",
    "ping",
    "server/discover",
    "tools/list",
    "tools/call",
];

/// The registry tool of a `tools/call`, the name of another known method,
/// `notification` for a notification, else `unknown`. A name the caller
/// made up never gets through: only the registry's own names do.
fn mcp_tool(body: &[u8]) -> &'static str {
    let Ok(msg) = serde_json::from_slice::<RpcCall>(body) else {
        return "unknown";
    };
    if msg.method == "tools/call" {
        return msg
            .params
            .and_then(|p| p.name)
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .and_then(bookmarks_tools::tool)
            .map_or("unknown", |t| t.name);
    }
    if msg.method.starts_with("notifications/") {
        return "notification";
    }
    MCP_METHODS
        .into_iter()
        .find(|m| *m == msg.method)
        .unwrap_or("unknown")
}

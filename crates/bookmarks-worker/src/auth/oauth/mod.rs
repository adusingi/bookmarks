//! The OAuth 2.1 authorization server for MCP clients (ticket 06), per the
//! MCP authorization spec revision 2026-07-28. The Worker is both the
//! authorization server and the resource server.
//!
//! | Route | Job |
//! |---|---|
//! | `GET /.well-known/oauth-protected-resource[/mcp\|/api/v1]` | RFC 9728 metadata |
//! | `GET /.well-known/oauth-authorization-server` | RFC 8414 metadata |
//! | `POST /oauth/register` | RFC 7591 registration (deprecated by MCP, kept) |
//! | `GET`/`POST /oauth/authorize` | consent behind the owner session |
//! | `POST /oauth/token` | code + PKCE S256, refresh with rotation |
//! | `POST /oauth/revoke` | RFC 7009 |
//!
//! Clients are Client ID Metadata Documents (an `https` `client_id`) or
//! registered ones. Machine endpoints answer JSON with open CORS (browser
//! clients such as the MCP Inspector call them; no cookies are read).

mod authorize;
mod cimd;
pub mod client;
pub mod grants;
pub mod metadata;
mod register;
pub mod store;
mod token;

use serde_json::{Value, json};

use crate::host::Host;
use crate::http::{Request, Response};

pub use metadata::{AS_PATH, PRM_PATH};

/// True for the paths this module answers.
#[must_use]
pub fn is_oauth_path(path: &str) -> bool {
    path == AS_PATH
        || path == PRM_PATH
        || path.starts_with("/.well-known/oauth-protected-resource/")
        || path.starts_with("/oauth/")
}

/// Answer an OAuth route (the caller checked [`is_oauth_path`]).
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let path = req.url.path();
    let browser_page = path == "/oauth/authorize";
    if req.method == "OPTIONS" && !browser_page {
        return cors(Response::empty(204))
            .header("access-control-allow-methods", "GET, POST, OPTIONS")
            .header(
                "access-control-allow-headers",
                "Authorization, Content-Type, MCP-Protocol-Version",
            )
            .header("access-control-max-age", "86400");
    }
    match (req.method.as_str(), path) {
        ("GET" | "HEAD", AS_PATH) => public_json(&metadata::authorization_server(req)),
        ("GET" | "HEAD", _) if path.starts_with(PRM_PATH) => {
            match metadata::protected_resource(req, path) {
                Some(doc) => public_json(&doc),
                None => oauth_error(404, "not_found", "No protected resource here"),
            }
        }
        ("GET" | "POST", "/oauth/authorize") => authorize::handle(host, req).await,
        ("POST", "/oauth/register") => register::handle(host, req).await,
        ("POST", "/oauth/token") => token::handle(host, req).await,
        ("POST", "/oauth/revoke") => token::revoke(host, req).await,
        (_, "/oauth/register" | "/oauth/token" | "/oauth/revoke") => {
            oauth_error(405, "invalid_request", "Use POST").header("allow", "POST")
        }
        _ => oauth_error(404, "not_found", "No OAuth route here"),
    }
}

fn cors(res: Response) -> Response {
    res.header("access-control-allow-origin", "*")
}

/// A cacheable metadata document.
fn public_json(value: &Value) -> Response {
    cors(Response::json(200, value)).header("cache-control", "public, max-age=300")
}

/// A JSON answer of a machine endpoint: never cached (it may hold tokens).
pub(crate) fn json_response(status: u16, value: &Value) -> Response {
    cors(Response::json(status, value))
        .header("cache-control", "no-store")
        .header("pragma", "no-cache")
}

/// `{ "error", "error_description" }` (RFC 6749 §5.2).
pub(crate) fn oauth_error(status: u16, error: &str, description: &str) -> Response {
    json_response(
        status,
        &json!({ "error": error, "error_description": description }),
    )
}

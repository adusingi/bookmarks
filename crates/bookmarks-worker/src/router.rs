//! Top-level routing: the APIs, the sign-in routes (ticket 05), OAuth and
//! `/admin/tokens` (ticket 06), the agent surface (ticket 07), then the HTML
//! pages (ticket 03). Static assets (CSS, script, fonts) never reach the
//! Worker: Workers Static Assets serves every path that is a file in
//! `web/dist` first.
//!
//! Every API call is measured ([`usage::Meter`], ticket 09): one usage data
//! point with its surface, tool, status and latency, after the response is
//! built.

use crate::host::Host;
use crate::http::{Request, Response};
use crate::usage::Meter;
use crate::{agents, api, auth, legacy, mcp, pages, registry};

/// Answer `req`, and record its usage when it is an API call.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let meter = Meter::start(host, req);
    let res = route(host, req).await;
    meter.finish(host, &res);
    res
}

async fn route(host: &dyn Host, req: &Request) -> Response {
    let path = req.url.path();
    if path == api::PREFIX || path.starts_with("/api/v1/") {
        return api::handle(host, req).await;
    }
    if legacy::is_legacy(path) {
        // A rate-limiter failure lets the call through (the host logged it).
        if !host.rate_limit(req.client_ip()).await.unwrap_or(true) {
            return legacy::old_error(429, "Too many requests").header("retry-after", "60");
        }
        return legacy::handle(host, req).await;
    }
    // Sign-in: /login, /login/*, /logout (ticket 05).
    if auth::is_auth_path(path) {
        return auth::handle(host, req).await;
    }
    // Agent auth (ticket 06): OAuth discovery and endpoints, /admin/tokens.
    if auth::oauth::is_oauth_path(path) {
        return auth::oauth::handle(host, req).await;
    }
    if auth::admin::is_admin_tokens_path(path) {
        return auth::admin::handle(host, req).await;
    }
    // Agent surface (ticket 07): MCP, the UTCP manual, the A2A card, llms.txt.
    if path == mcp::MCP_PATH {
        return mcp::handle(host, req).await;
    }
    if agents::is_document_path(path) {
        return agents::handle(host, req).await;
    }
    // The MCP Registry's HTTP domain proof (ticket 09).
    if path == registry::AUTH_PATH {
        return registry::auth(host, req);
    }
    // Pages: `/`, `/admin` (03), `/capture`, `/save` (04), `/agents` (09).
    if let Some(res) = pages::handle(host, req).await {
        return res;
    }
    Response::empty(404)
        .header("content-type", "text/plain; charset=utf-8")
        .with_body(b"Not found. The API is described at /api/v1/openapi.json\n".to_vec())
}

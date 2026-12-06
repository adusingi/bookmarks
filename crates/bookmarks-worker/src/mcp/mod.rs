//! `/mcp`: a stateless MCP server over Streamable HTTP, a thin adapter over
//! the tool registry (map decision D4).
//!
//! Dual-era, as MCP 2026-07-28 allows:
//! - **Modern** (2026-07-28): every request carries
//!   `params._meta["io.modelcontextprotocol/protocolVersion"]` and the
//!   `MCP-Protocol-Version`, `Mcp-Method` and (for `tools/call`) `Mcp-Name`
//!   headers, which must match the body. Results carry `resultType`.
//! - **Legacy** (2025-11-25, 2025-06-18, 2025-03-26): `initialize`, then
//!   plain requests. No session is minted (`Mcp-Session-Id` is ignored).
//!
//! One JSON-RPC message per POST, answered with one JSON object (no SSE);
//! notifications get 202; batches are refused (no revision served here
//! after 2025-03-26 has them). GET and DELETE get 405.
//!
//! Auth: only `Authorization: Bearer` counts (a personal access token, or
//! an OAuth access token whose audience is `<origin>/mcp`); cookies are
//! ignored, so a browser page cannot ride the owner's session. A token that
//! is sent must be valid (else 401). Public tools need none; a write tool
//! without a token is HTTP 401 with `WWW-Authenticate: Bearer
//! resource_metadata="<origin>/.well-known/oauth-protected-resource/mcp"`,
//! so the client starts OAuth; a read-only token gets 403
//! `insufficient_scope`. Every POST counts against the API rate limit.

mod era;
mod methods;
pub mod rpc;

use bookmarks_tools::ErrorKind;
use serde_json::{Map, Value, json};
use url::Url;

use crate::auth::{OwnerAuth, with_challenge};
use crate::host::Host;
use crate::http::{MAX_BODY_BYTES, Request, Response};
use era::select_era;
use methods::{Call, Fail};
use rpc::{
    FORBIDDEN, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, PARSE_ERROR, RATE_LIMITED,
    RpcError, UNAUTHORIZED,
};

pub use bookmarks_tools::agents::MCP_PATH;

/// Worker variable: more browser origins allowed to call `/mcp`
/// (comma-separated, for example `https://inspector.example`).
pub const ALLOWED_ORIGINS_VAR: &str = "MCP_ALLOWED_ORIGINS";

/// Which protocol generation a request follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    /// 2026-07-28: per-request `_meta`, no handshake.
    Modern,
    /// 2025-11-25 and older: `initialize` handshake.
    Legacy,
}

/// Handle a request to [`MCP_PATH`].
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let origin = req.header("origin").map(str::to_owned);
    if let Some(o) = origin.as_deref()
        && !origin_allowed(host, req, o)
    {
        // DNS-rebinding defence (the spec's MUST): 403, no CORS headers.
        let err = RpcError::new(INVALID_REQUEST, format!("Origin {o} is not allowed"));
        return Response {
            status: 403,
            ..err.into_response(None, Era::Modern)
        };
    }
    let res = match req.method.as_str() {
        "OPTIONS" => Response::empty(204)
            .header("access-control-allow-methods", "POST, OPTIONS")
            .header(
                "access-control-allow-headers",
                "Content-Type, Accept, Authorization, MCP-Protocol-Version, Mcp-Method, \
                 Mcp-Name, Mcp-Session-Id, Last-Event-ID",
            )
            .header("access-control-max-age", "86400"),
        "POST" => post(host, req).await,
        _ => Response::empty(405).header("allow", "POST, OPTIONS"),
    };
    // Only allowed origins get here. No credentials (cookies) are used, so
    // CORS can be open; a browser origin is echoed for clarity.
    res.header(
        "access-control-allow-origin",
        origin.unwrap_or_else(|| "*".to_owned()),
    )
    .header("access-control-expose-headers", "WWW-Authenticate")
    .header("vary", "Origin")
}

/// A browser origin may call `/mcp` when it is this site, a loopback
/// development tool (MCP Inspector and the like), or listed in
/// [`ALLOWED_ORIGINS_VAR`]. Agents outside a browser send no `Origin`.
fn origin_allowed(host: &dyn Host, req: &Request, origin: &str) -> bool {
    if origin == req.url.origin().ascii_serialization() {
        return true;
    }
    let loopback = Url::parse(origin).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    });
    loopback
        || host
            .var(ALLOWED_ORIGINS_VAR)
            .is_some_and(|list| list.split(',').any(|o| o.trim() == origin))
}

async fn post(host: &dyn Host, req: &Request) -> Response {
    // A rate-limiter failure lets the call through (the host logged it).
    if !host.rate_limit(req.client_ip()).await.unwrap_or(true) {
        let err = RpcError::new(RATE_LIMITED, "Too many requests; retry after a minute");
        return err.into_response(None, Era::Modern);
    }
    if req.body.len() > MAX_BODY_BYTES {
        let err = RpcError::new(
            INVALID_REQUEST,
            format!("Body is larger than {MAX_BODY_BYTES} bytes"),
        );
        return Response {
            status: 413,
            ..err.into_response(None, Era::Modern)
        };
    }
    match message(host, req).await {
        Ok(res) => res,
        Err((id, era, fail)) => fail_response(req, id.as_ref(), era, fail),
    }
}

fn fail_response(req: &Request, id: Option<&Value>, era: Era, fail: Fail) -> Response {
    match fail {
        Fail::Rpc(err) => err.into_response(id, era),
        Fail::Auth(err) => {
            let code = match err.kind {
                ErrorKind::Unauthorized => UNAUTHORIZED,
                ErrorKind::Forbidden => FORBIDDEN,
                _ => INTERNAL_ERROR,
            };
            let rpc = RpcError {
                data: Some(json!({ "code": err.code })),
                ..RpcError::new(code, err.message.clone())
            };
            with_challenge(req, &err, rpc.into_response(id, era))
        }
    }
}

type Failure = (Option<Value>, Era, Fail);

fn invalid(id: Option<&Value>, code: i64, message: impl Into<String>) -> Failure {
    let err = RpcError::new(code, message);
    (id.cloned(), Era::Modern, Fail::Rpc(err))
}

async fn message(host: &dyn Host, req: &Request) -> Result<Response, Failure> {
    let body: Value = serde_json::from_slice(&req.body)
        .map_err(|e| invalid(None, PARSE_ERROR, format!("Parse error: {e}")))?;
    let Value::Object(msg) = body else {
        let what = if body.is_array() {
            "Batches are not supported; send one JSON-RPC message per POST"
        } else {
            "Expected a JSON-RPC request object"
        };
        return Err(invalid(None, INVALID_REQUEST, what));
    };
    let id = msg.get("id").filter(|v| !v.is_null()).cloned();
    let method = match (
        msg.get("jsonrpc").and_then(Value::as_str),
        msg.get("method"),
    ) {
        (Some("2.0"), Some(Value::String(m))) => m.as_str(),
        _ => {
            return Err(invalid(
                id.as_ref(),
                INVALID_REQUEST,
                "Expected {\"jsonrpc\": \"2.0\", \"method\": …}",
            ));
        }
    };
    let Some(id) = id else {
        if msg.contains_key("id") {
            return Err(invalid(None, INVALID_REQUEST, "id must not be null"));
        }
        // A notification (for example notifications/initialized): accepted, ignored.
        return Ok(Response::empty(202));
    };
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return Err(invalid(
            None,
            INVALID_REQUEST,
            "id must be a string or an integer",
        ));
    }
    let empty = Map::new();
    let params = match msg.get("params") {
        None => &empty,
        Some(Value::Object(p)) => p,
        Some(_) => {
            return Err(invalid(
                Some(&id),
                INVALID_PARAMS,
                "params must be an object",
            ));
        }
    };
    let era = select_era(req, method, params)
        .map_err(|(era, e)| (Some(id.clone()), era, Fail::Rpc(e)))?;
    let caller = caller(host, req)
        .await
        .map_err(|e| (Some(id.clone()), era, Fail::Auth(e)))?;
    let origin = req.url.origin().ascii_serialization();
    let call = Call {
        host,
        origin: &origin,
        era,
        caller,
    };
    let result = methods::call(&call, method, params)
        .await
        .map_err(|f| (Some(id.clone()), era, f))?;
    Ok(rpc::result(&id, &result))
}

/// The bearer token's owner auth; `None` without an `Authorization` header.
async fn caller(
    host: &dyn Host,
    req: &Request,
) -> Result<Option<OwnerAuth>, bookmarks_tools::ToolError> {
    if req.header("authorization").is_none() {
        return Ok(None);
    }
    OwnerAuth::from_request(host, req).await.map(Some)
}

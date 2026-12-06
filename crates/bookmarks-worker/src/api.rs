//! `/api/v1`: the REST view of the tool registry.
//!
//! Every route is a registry tool (plus `openapi.json`). Responses use the
//! envelope. Public reads carry open CORS headers; writes do not (a browser
//! on another origin cannot call them), and they need [`OwnerAuth`] with the
//! `write` scope (a session, a token or an OAuth access token). Every
//! call except a CORS preflight counts against the rate limit.

use bookmarks_tools::rest::{Route, build_input, route};
use bookmarks_tools::{ErrorBody, ErrorKind, OkfBundle, RestOutput, Scope, ToolError, openapi};

use crate::auth::{AccessScope, OwnerAuth, with_challenge};
use crate::backend::HostBackend;
use crate::host::Host;
use crate::http::{MAX_BODY_BYTES, Request, Response};

/// Path prefix of the versioned API.
pub const PREFIX: &str = "/api/v1";
/// Path of the OpenAPI document.
pub const OPENAPI_PATH: &str = bookmarks_tools::agents::OPENAPI_PATH;

/// `{ "success": false, "error": { "code", "message" } }`, in this order.
#[derive(serde::Serialize)]
struct ErrorEnvelope {
    success: bool,
    error: ErrorBody,
}

/// The envelope response of a failed call.
#[must_use]
pub fn error_response(err: &ToolError) -> Response {
    let body = ErrorEnvelope {
        success: false,
        error: ErrorBody::from(err),
    };
    let res = Response::json(err.status(), &body).header("cache-control", "no-store");
    match err.kind {
        ErrorKind::RateLimited => res.header("retry-after", "60"),
        _ => res,
    }
}

/// 429 `rate_limited`.
#[must_use]
pub fn rate_limited() -> ToolError {
    ToolError::new(
        ErrorKind::RateLimited,
        "rate_limited",
        "Too many requests; retry after a minute",
    )
}

/// Handle a request under [`PREFIX`].
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let (res, public) = match dispatch(host, req).await {
        Ok(ok) => ok,
        Err(err) => (
            with_challenge(req, &err, error_response(&err)),
            public_path(req),
        ),
    };
    if public {
        res.header("access-control-allow-origin", "*")
    } else {
        res
    }
}

/// True when the request is a public read, or the preflight of one (so
/// CORS is open on it). Writes never get CORS headers, not even errors.
fn public_path(req: &Request) -> bool {
    let path = req.url.path();
    let method = if req.method == "OPTIONS" {
        "GET"
    } else {
        req.method.as_str()
    };
    path == OPENAPI_PATH
        || matches!(route(method, path), Route::Tool(t, _) if t.scope == Scope::Public)
}

async fn dispatch(host: &dyn Host, req: &Request) -> Result<(Response, bool), ToolError> {
    if req.method == "OPTIONS" {
        return Ok((preflight(), public_path(req)));
    }
    // A rate-limiter failure lets the call through (the host logged it).
    if !host.rate_limit(req.client_ip()).await.unwrap_or(true) {
        return Err(rate_limited());
    }
    let path = req.url.path();
    if path == OPENAPI_PATH {
        if req.method != "GET" {
            return Ok((not_allowed(&["GET"]), true));
        }
        let origin = req.url.origin().ascii_serialization();
        let doc =
            Response::json(200, &openapi(&origin)).header("cache-control", "public, max-age=3600");
        return Ok((doc, true));
    }
    // Auth introspection (`bookmarks status`); not a registry tool.
    if path == crate::auth::introspect::TOKEN_PATH {
        return Ok((crate::auth::introspect::handle(host, req).await?, false));
    }
    let (tool, params) = match route(&req.method, path) {
        Route::Tool(tool, params) => (tool, params),
        Route::MethodNotAllowed(methods) => {
            let names: Vec<&str> = methods.iter().map(|m| m.as_str()).collect();
            return Ok((not_allowed(&names), public_path(req)));
        }
        Route::NotFound => {
            return Err(ToolError::new(
                ErrorKind::NotFound,
                "not_found",
                format!("No API route at {path}; see {OPENAPI_PATH}"),
            ));
        }
    };
    let public = tool.scope == Scope::Public;
    if tool.scope == Scope::Write {
        OwnerAuth::from_request(host, req)
            .await?
            .require(AccessScope::Write)?;
    }
    if req.body.len() > MAX_BODY_BYTES {
        return Err(ToolError::new(
            ErrorKind::TooLarge,
            "payload_too_large",
            format!("Body is larger than {MAX_BODY_BYTES} bytes"),
        ));
    }
    let input = build_input(tool, &params, &req.query_pairs(), &req.body)?;
    let backend = HostBackend { host };
    let data = tool.call(&backend, input).await?;
    // A zip route answers JSON to a caller that asks only for JSON (UTCP).
    let wants_json = req
        .header("accept")
        .is_some_and(|a| a.contains("application/json") && !a.contains("application/zip"));
    let output = match tool.rest.output {
        RestOutput::Zip if wants_json => RestOutput::Json,
        other => other,
    };
    let res = match output {
        RestOutput::Json | RestOutput::JsonCreated => {
            let created = tool.rest.output == RestOutput::JsonCreated
                && serde_json::from_str::<Created>(data.get()).is_ok_and(|c| c.created);
            let body = format!("{{\"success\":true,\"data\":{}}}", data.get());
            Response::empty(if created { 201 } else { 200 })
                .header("content-type", "application/json")
                .header("cache-control", "no-store")
                .with_body(body.into_bytes())
        }
        RestOutput::Zip => zip_response(data.get())?,
    };
    Ok((res, public))
}

fn zip_response(raw: &str) -> Result<Response, ToolError> {
    let bundle: OkfBundle = serde_json::from_str(raw).map_err(|_| ToolError::internal())?;
    let bytes = crate::okf::to_zip(&bundle).ok_or_else(ToolError::internal)?;
    let date = bundle.generated_at.get(..10).unwrap_or("export");
    Ok(Response::empty(200)
        .header("content-type", "application/zip")
        .header(
            "content-disposition",
            format!("attachment; filename=\"bookmarks-okf-{date}.zip\""),
        )
        .header("cache-control", "no-store")
        .with_body(bytes))
}

/// The `created` flag of a `save_bookmark` result.
#[derive(serde::Deserialize)]
struct Created {
    #[serde(default)]
    created: bool,
}

/// 405 with the `Allow` header.
fn not_allowed(methods: &[&str]) -> Response {
    let err = ToolError::new(
        ErrorKind::MethodNotAllowed,
        "method_not_allowed",
        format!("Use {} for this route", methods.join(" or ")),
    );
    error_response(&err).header("allow", methods.join(", "))
}

fn preflight() -> Response {
    Response::empty(204)
        .header("access-control-allow-methods", "GET, OPTIONS")
        .header(
            "access-control-allow-headers",
            "Content-Type, X-Bookmarks-Surface",
        )
        .header("access-control-max-age", "86400")
}

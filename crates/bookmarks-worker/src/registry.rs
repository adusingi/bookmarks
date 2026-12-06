//! The official MCP Registry (ticket 09): the HTTP domain proof.
//!
//! `mcp-publisher login http --domain bookmarks.mobayilo.com` makes the
//! registry fetch `GET /.well-known/mcp-registry-auth` and check the public
//! key line in it (`v=MCPv1; k=ed25519; p=<base64 public key>`); that
//! proves control of the domain. The owner keeps the private key; the
//! Worker serves only the public line, from the Worker secret or variable
//! [`AUTH_VAR`]. Unset, the route answers 404, so a copy of this project
//! claims nothing by accident.
//!
//! The registry wants exactly `200` and `text/plain` (no redirect, at most
//! 4096 bytes). `server.json` at the repo root is the entry itself; see
//! docs/RUNBOOK.md, "Publish to the MCP Registry".

use crate::host::Host;
use crate::http::{Request, Response};

/// Path the registry fetches.
pub const AUTH_PATH: &str = "/.well-known/mcp-registry-auth";
/// Worker secret (or variable) holding the proof line(s).
pub const AUTH_VAR: &str = "MCP_REGISTRY_AUTH";
/// The registry reads at most this many bytes.
const MAX_BYTES: usize = 4096;

/// Answer [`AUTH_PATH`].
#[must_use]
pub fn auth(host: &dyn Host, req: &Request) -> Response {
    if !matches!(req.method.as_str(), "GET" | "HEAD") {
        return Response::empty(405).header("allow", "GET, HEAD");
    }
    let value = host
        .var(AUTH_VAR)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty() && v.len() < MAX_BYTES);
    match value {
        Some(line) => Response::empty(200)
            .header("content-type", "text/plain; charset=utf-8")
            .header("cache-control", "no-store")
            .with_body(format!("{line}\n").into_bytes()),
        None => Response::empty(404)
            .header("content-type", "text/plain; charset=utf-8")
            .header("cache-control", "no-store")
            .with_body(b"Not found\n".to_vec()),
    }
}

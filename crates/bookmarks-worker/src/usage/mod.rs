//! Usage metrics (ticket 09): one Workers Analytics Engine data point per
//! API call, written after the response is built.
//!
//! A data point holds only fixed words and two numbers. Every text field is
//! a `&'static str` taken from a closed list (the surfaces below, the
//! registry's tool names, a few fixed route names), so a URL, a title, a
//! query, an IP address, a user agent or a token cannot get into it: the
//! type does not allow text from the request.
//!
//! | Column | Field | Values |
//! |---|---|---|
//! | `index1` | surface (the sampling key) | as `blob1` |
//! | `blob1` | surface | `rest`, `utcp`, `mcp`, `cli`, `ui`, `bookmarklet`, `shortcut`, `legacy`, `discovery` |
//! | `blob2` | tool | a registry tool name, an MCP method, a fixed route name, or `unknown` |
//! | `blob3` | outcome | `ok`, or `error` (HTTP status ≥ 400, a JSON-RPC error, or an MCP tool result with `isError`) |
//! | `double1` | HTTP status | `200`, `401`, `429`, … |
//! | `double2` | latency in milliseconds | `12` |
//!
//! [`Host::write_usage`] writes it without waiting, and a failing or
//! missing Analytics Engine binding never changes the response.

mod classify;

pub use classify::{SURFACE_HEADER, classify};

use crate::host::Host;
use crate::http::{Request, Response};

/// Where a call came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// `/api/v1` without a known `X-Bookmarks-Surface` header.
    Rest,
    /// `/api/v1` with `X-Bookmarks-Surface: utcp` (the UTCP manual's call
    /// templates send it), and `GET /utcp`.
    Utcp,
    /// `POST /mcp`.
    Mcp,
    /// `/api/v1` with `X-Bookmarks-Surface: cli` (the `bookmarks` CLI).
    Cli,
    /// The owner's admin and the board's scripts: `X-Bookmarks-Surface: ui`,
    /// or a session call with `X-CSRF-Token`.
    Ui,
    /// `/save`, the bookmarklet's window.
    Bookmarklet,
    /// `/api/v1` with `X-Bookmarks-Surface: shortcut` (the iOS Shortcut
    /// built from the `/capture` steps).
    Shortcut,
    /// The old `/api/*` routes, called by something other than our pages.
    Legacy,
    /// The agent card and `/llms.txt`.
    Discovery,
}

impl Surface {
    /// The stored name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Utcp => "utcp",
            Self::Mcp => "mcp",
            Self::Cli => "cli",
            Self::Ui => "ui",
            Self::Bookmarklet => "bookmarklet",
            Self::Shortcut => "shortcut",
            Self::Legacy => "legacy",
            Self::Discovery => "discovery",
        }
    }

    /// Every surface, for docs and tests.
    pub const ALL: [Self; 9] = [
        Self::Rest,
        Self::Utcp,
        Self::Mcp,
        Self::Cli,
        Self::Ui,
        Self::Bookmarklet,
        Self::Shortcut,
        Self::Legacy,
        Self::Discovery,
    ];
}

/// What one call was, before the response exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    /// The surface.
    pub surface: Surface,
    /// The tool or route name; never text from the request.
    pub tool: &'static str,
}

/// One data point, in Analytics Engine terms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataPoint {
    /// `index1`: the surface.
    pub index: &'static str,
    /// `blob1` (surface), `blob2` (tool), `blob3` (outcome).
    pub blobs: [&'static str; 3],
    /// `double1` (HTTP status), `double2` (latency in ms).
    pub doubles: [f64; 2],
}

impl DataPoint {
    /// The data point of `call`, answered with `res` after `latency_ms`.
    #[must_use]
    pub fn new(call: Call, res: &Response, latency_ms: i64) -> Self {
        let outcome = if failed(call, res) { "error" } else { "ok" };
        // Statuses and latencies are far below 2^53: the f64 is exact.
        #[allow(clippy::cast_precision_loss)]
        let latency = latency_ms.max(0) as f64;
        Self {
            index: call.surface.as_str(),
            blobs: [call.surface.as_str(), call.tool, outcome],
            doubles: [f64::from(res.status), latency],
        }
    }
}

/// True when the call failed: an HTTP error status, or (MCP) a JSON-RPC
/// error or a tool result with `isError: true` in a 200 answer.
fn failed(call: Call, res: &Response) -> bool {
    if res.status >= 400 {
        return true;
    }
    if call.surface != Surface::Mcp || res.status != 200 {
        return false;
    }
    serde_json::from_slice::<RpcReply>(&res.body)
        .is_ok_and(|r| r.error.is_some() || r.result.is_some_and(|x| x.is_error))
}

/// The parts of a JSON-RPC answer that tell success from failure; every
/// other field is skipped without being kept.
#[derive(serde::Deserialize)]
struct RpcReply {
    #[serde(default)]
    error: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    result: Option<ToolResult>,
}

#[derive(serde::Deserialize)]
struct ToolResult {
    #[serde(default, rename = "isError")]
    is_error: bool,
}

/// Measures one call: start it before routing, finish it with the response.
pub struct Meter {
    call: Option<Call>,
    start_ms: i64,
}

impl Meter {
    /// Start measuring `req`; a request that is not an API call (a page, a
    /// preflight, a sign-in route) is not measured.
    #[must_use]
    pub fn start(host: &dyn Host, req: &Request) -> Self {
        Self {
            call: classify(req),
            start_ms: host.now_ms(),
        }
    }

    /// Write the data point of the finished call (fire and forget).
    pub fn finish(self, host: &dyn Host, res: &Response) {
        if let Some(call) = self.call {
            let latency = host.now_ms().saturating_sub(self.start_ms);
            host.write_usage(&DataPoint::new(call, res, latency));
        }
    }
}

#[cfg(test)]
mod tests;

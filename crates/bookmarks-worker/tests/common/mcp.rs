//! MCP request helpers: legacy and modern (2026-07-28) JSON-RPC POSTs.

use bookmarks_tools::agents::MODERN_VERSION;
use bookmarks_worker::http::{Request, Response};
use serde_json::{Value, json};

use super::{TestHost, request};

/// A POST to `/mcp` with this raw body.
pub fn post(body: &str) -> Request {
    let mut req = request("POST", "/mcp")
        .with_header("content-type", "application/json")
        .with_header("accept", "application/json, text/event-stream");
    req.body = body.as_bytes().to_vec();
    req
}

/// A legacy request (no `_meta`, no protocol header).
pub fn legacy(method: &str, params: Value) -> Request {
    post(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string())
}

/// A modern request with matching headers.
pub fn modern(method: &str, mut params: Value) -> Request {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
    });
    let name = params["name"].as_str().map(str::to_owned);
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let mut req = post(&body.to_string())
        .with_header("MCP-Protocol-Version", MODERN_VERSION)
        .with_header("Mcp-Method", method);
    if let Some(name) = name {
        req = req.with_header("Mcp-Name", &name);
    }
    req
}

/// A `tools/call` (legacy) of `name` with `arguments`.
pub fn call(name: &str, arguments: Value) -> Request {
    legacy(
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

/// `req` with `Authorization: Bearer <token>`.
pub fn bearer(req: Request, token: &str) -> Request {
    req.with_header("authorization", &format!("Bearer {token}"))
}

impl TestHost {
    /// Send to `/mcp`: the status and the JSON body (`null` when empty).
    pub fn mcp(&self, req: &Request) -> (u16, Value, Response) {
        let res = self.send(req);
        let v = serde_json::from_slice(&res.body).unwrap_or(Value::Null);
        (res.status, v, res)
    }
}

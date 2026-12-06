//! The MCP methods: `initialize` (legacy), `server/discover`, `ping`,
//! `tools/list` and `tools/call`. Tools come from the registry and run
//! through [`ToolDef::call`](bookmarks_tools::ToolDef::call) on the same
//! backend as the REST API, so validation and results are the same.

use bookmarks_tools::agents::{
    INSTRUCTIONS, LEGACY_VERSIONS, PROTOCOL_VERSIONS, SERVER_NAME, SERVICE_NAME, SERVICE_VERSION,
    mcp_tool,
};
use bookmarks_tools::{Scope, TOOLS, ToolError, tool};
use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::Era;
use super::rpc::{INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, RpcError};
use crate::auth::{AccessScope, OwnerAuth};
use crate::backend::HostBackend;
use crate::host::Host;

/// How long a client may cache `tools/list` and `server/discover` (1 hour).
const TTL_MS: u64 = 3_600_000;

/// Why a method failed: a JSON-RPC error, or an auth error that becomes
/// HTTP 401/403 with a `WWW-Authenticate` challenge.
#[derive(Debug)]
pub enum Fail {
    /// A protocol error.
    Rpc(RpcError),
    /// No owner token, or one without the needed scope.
    Auth(ToolError),
}

impl From<RpcError> for Fail {
    fn from(err: RpcError) -> Self {
        Self::Rpc(err)
    }
}

/// What a request needs to run a method.
pub struct Call<'a> {
    /// The platform.
    pub host: &'a dyn Host,
    /// The request's origin, for `websiteUrl`.
    pub origin: &'a str,
    /// The protocol generation.
    pub era: Era,
    /// The checked bearer token, if one was sent.
    pub caller: Option<OwnerAuth>,
}

/// Run `method` and return its result, serialized.
pub async fn call(
    c: &Call<'_>,
    method: &str,
    params: &Map<String, Value>,
) -> Result<Box<RawValue>, Fail> {
    let mut result = match (method, c.era) {
        ("initialize", Era::Legacy) => initialize(c, params),
        ("server/discover", _) => discover(c),
        ("ping", _) => json!({}),
        ("tools/list", _) => tools_list(c.era),
        ("tools/call", _) => return tools_call(c, params).await,
        _ => {
            return Err(Fail::Rpc(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {method}"),
            )));
        }
    };
    if let (Some(Value::Object(extra)), Some(r)) = (modern_fields(c), result.as_object_mut()) {
        r.extend(extra);
    }
    Ok(raw(&result)?)
}

/// The fields every modern result carries; `None` for legacy.
fn modern_fields(c: &Call<'_>) -> Option<Value> {
    (c.era == Era::Modern).then(|| {
        json!({
            "resultType": "complete",
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info(c.origin) },
        })
    })
}

fn raw(value: &impl Serialize) -> Result<Box<RawValue>, RpcError> {
    serde_json::value::to_raw_value(value)
        .map_err(|_| RpcError::new(INTERNAL_ERROR, "Internal error; retry later"))
}

fn server_info(origin: &str) -> Value {
    json!({
        "name": SERVER_NAME,
        "title": SERVICE_NAME,
        "version": SERVICE_VERSION,
        "description": "Search and save the owner's bookmarks (saved links).",
        "websiteUrl": origin,
    })
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Legacy handshake: answer with the client's version when we speak it,
/// else our newest legacy version. No session is minted.
fn initialize(c: &Call<'_>, params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|v| LEGACY_VERSIONS.contains(v))
        .unwrap_or(LEGACY_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server_info(c.origin),
        "instructions": INSTRUCTIONS,
    })
}

fn discover(c: &Call<'_>) -> Value {
    let mut result = json!({
        "supportedVersions": PROTOCOL_VERSIONS,
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    });
    if c.era == Era::Legacy {
        result["serverInfo"] = server_info(c.origin);
    }
    result
}

fn tools_list(era: Era) -> Value {
    let tools: Vec<Value> = TOOLS.iter().map(mcp_tool).collect();
    let mut result = json!({ "tools": tools });
    if era == Era::Modern {
        result["ttlMs"] = json!(TTL_MS);
        result["cacheScope"] = json!("public");
    }
    result
}

/// A `tools/call` result. The tool output is serialized once, by the tool,
/// and embedded as is (text and `structuredContent`).
#[derive(Serialize)]
struct CallResult<'a> {
    content: [TextContent<'a>; 1],
    #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
    structured: Option<&'a RawValue>,
    #[serde(rename = "isError", skip_serializing_if = "std::ops::Not::not")]
    is_error: bool,
    #[serde(flatten)]
    modern: Option<Value>,
}

#[derive(Serialize)]
struct TextContent<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

/// Protocol errors (no tool name, unknown tool, arguments not an object)
/// are JSON-RPC errors; a write tool without an owner token is HTTP 401 (or
/// 403 for a read-only token), so the client starts OAuth; everything the
/// tool reports, input validation included, is a result with
/// `isError: true`, so the model can fix its call.
async fn tools_call(c: &Call<'_>, params: &Map<String, Value>) -> Result<Box<RawValue>, Fail> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "params.name must be a tool name"))?;
    let def = tool(name).ok_or_else(|| {
        let names: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
        RpcError::new(
            INVALID_PARAMS,
            format!("Unknown tool: {name}. Tools: {}", names.join(", ")),
        )
    })?;
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => {
            return Err(Fail::Rpc(RpcError::new(
                INVALID_PARAMS,
                "params.arguments must be an object",
            )));
        }
    };
    if def.scope == Scope::Write {
        let caller = c.caller.ok_or_else(|| {
            ToolError::unauthorized(format!(
                "{name} needs the owner's authorization: connect with OAuth (see WWW-Authenticate) or send Authorization: Bearer <token>"
            ))
        });
        caller
            .and_then(|a| a.require(AccessScope::Write))
            .map_err(Fail::Auth)?;
    }
    let backend = HostBackend { host: c.host };
    let modern = modern_fields(c);
    let result = match def.call(&backend, arguments).await {
        Ok(output) => raw(&CallResult {
            content: [TextContent {
                kind: "text",
                text: output.get(),
            }],
            structured: Some(&output),
            is_error: false,
            modern,
        }),
        Err(err) => raw(&CallResult {
            content: [TextContent {
                kind: "text",
                text: &format!("{}: {}", err.code, err.message),
            }],
            structured: None,
            is_error: true,
            modern,
        }),
    };
    Ok(result?)
}

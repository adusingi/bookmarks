//! MCP protocol revisions and the MCP tool definition of a registry tool.

use serde_json::{Value, json};

use crate::def::ToolDef;

/// The current MCP revision: per-request `_meta`, no handshake.
pub const MODERN_VERSION: &str = "2026-07-28";
/// Older revisions, served after an `initialize` handshake, newest first.
pub const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// Every revision the server speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = [
    MODERN_VERSION,
    LEGACY_VERSIONS[0],
    LEGACY_VERSIONS[1],
    LEGACY_VERSIONS[2],
];

/// One registry tool as an MCP `Tool` (`tools/list`): input and output
/// schemas (JSON Schema 2020-12, self-contained) and the behaviour hints.
#[must_use]
pub fn mcp_tool(t: &ToolDef) -> Value {
    json!({
        "name": t.name,
        "title": t.title,
        "description": t.description,
        "inputSchema": t.input_schema(),
        "outputSchema": t.output_schema(),
        "annotations": {
            "title": t.title,
            "readOnlyHint": t.effects.read_only,
            "destructiveHint": t.effects.destructive,
            "idempotentHint": t.effects.idempotent,
            "openWorldHint": t.effects.open_world,
        },
    })
}

//! The A2A agent card (`GET /.well-known/agent-card.json`), A2A 1.0
//! (`a2a.proto`, JSON field names in lowerCamelCase).
//!
//! Skills are the registry tools. Bookmarks speaks REST, UTCP and MCP, not
//! the A2A message protocol, so `supportedInterfaces` is empty (it may only
//! list real A2A endpoints) and the other interfaces are optional card
//! extensions, the hook A2A gives for this. The security schemes say how
//! write skills are authorised: a personal access token (bearer) or OAuth
//! 2.1 authorization code with PKCE; each write skill names them in its
//! `securityRequirements`. Read skills need nothing.

use serde_json::{Value, json};

use super::{
    AS_METADATA_PATH, INSTRUCTIONS, LLMS_PATH, MCP_PATH, OPENAPI_PATH, PROTOCOL_VERSIONS,
    SERVICE_NAME, SERVICE_VERSION, UTCP_PATH, UTCP_VERSION,
};
use crate::TOOLS;
use crate::def::{Scope, ToolDef};

/// Base of the extension URIs this card declares (stable, not per origin).
const EXTENSION_BASE: &str = "https://bookmarks.mobayilo.com/a2a/extensions";

/// The agent card, with links on `origin`.
#[must_use]
pub fn agent_card(origin: &str) -> Value {
    let skills: Vec<Value> = TOOLS.iter().map(skill).collect();
    json!({
        "name": SERVICE_NAME,
        "description": INSTRUCTIONS,
        "supportedInterfaces": [],
        "provider": { "organization": "Mobayilo", "url": "https://mobayilo.com" },
        "version": SERVICE_VERSION,
        "documentationUrl": format!("{origin}{LLMS_PATH}"),
        "capabilities": {
            "streaming": false,
            "pushNotifications": false,
            "extensions": [
                extension("mcp", "The skills as MCP tools (Streamable HTTP, stateless; OAuth 2.1 for write tools).", json!({
                    "url": format!("{origin}{MCP_PATH}"),
                    "protocolVersions": PROTOCOL_VERSIONS,
                })),
                extension("utcp", "The skills as a UTCP manual of HTTP call templates.", json!({
                    "url": format!("{origin}{UTCP_PATH}"),
                    "utcpVersion": UTCP_VERSION,
                })),
                extension("openapi", "The skills as a REST API, described by OpenAPI 3.1.", json!({
                    "url": format!("{origin}{OPENAPI_PATH}"),
                })),
            ],
        },
        "securitySchemes": {
            "personalToken": { "httpAuthSecurityScheme": {
                "description": "A personal access token (bkm_…) the owner makes at /admin/tokens, scope read or write.",
                "scheme": "Bearer",
            } },
            "oauth": { "oauth2SecurityScheme": {
                "description": "OAuth 2.1 for MCP clients; tokens are bound to the MCP endpoint.",
                "flows": { "authorizationCode": {
                    "authorizationUrl": format!("{origin}/oauth/authorize"),
                    "tokenUrl": format!("{origin}/oauth/token"),
                    "refreshUrl": format!("{origin}/oauth/token"),
                    "scopes": { "read": "Read bookmarks", "write": "Save and change bookmarks and categories" },
                    "pkceRequired": true,
                } },
                "oauth2MetadataUrl": format!("{origin}{AS_METADATA_PATH}"),
            } },
        },
        "defaultInputModes": ["application/json"],
        "defaultOutputModes": ["application/json"],
        "skills": skills,
    })
}

fn skill(t: &ToolDef) -> Value {
    let mut skill = json!({
        "id": t.name,
        "name": t.title,
        "description": t.description,
        "tags": t.tags,
        "examples": [format!("{} {}", t.name, t.example_input())],
        "inputModes": ["application/json"],
        "outputModes": ["application/json"],
    });
    if t.scope == Scope::Write {
        skill["securityRequirements"] = json!([
            { "schemes": { "personalToken": { "list": ["write"] } } },
            { "schemes": { "oauth": { "list": ["write"] } } },
        ]);
    }
    skill
}

fn extension(name: &str, description: &str, params: Value) -> Value {
    json!({
        "uri": format!("{EXTENSION_BASE}/{name}/v1"),
        "description": description,
        "required": false,
        "params": params,
    })
}

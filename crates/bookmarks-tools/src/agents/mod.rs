//! The agent-facing views of the registry besides REST: the MCP tool
//! definitions ([`mcp_tool`]), the UTCP manual ([`utcp_manual`]), the A2A
//! agent card ([`agent_card`]) and `/llms.txt` ([`llms_txt`]). Each is a
//! pure function of [`TOOLS`](crate::TOOLS) and the origin it is served
//! on; none describes a tool by hand. The Worker serves them (ticket 07);
//! the CLI can print them (ticket 10).

mod card;
mod llms;
mod mcp;
mod utcp;

pub use card::agent_card;
pub use llms::llms_txt;
pub use mcp::{LEGACY_VERSIONS, MODERN_VERSION, PROTOCOL_VERSIONS, mcp_tool};
pub use utcp::{SURFACE_HEADER, TOKEN_VARIABLE, UTCP_MANUAL_NAME, UTCP_VERSION, utcp_manual};

use serde_json::Value;

/// Path of the MCP endpoint.
pub const MCP_PATH: &str = "/mcp";
/// Path of the UTCP manual.
pub const UTCP_PATH: &str = "/utcp";
/// Path of the A2A agent card.
pub const AGENT_CARD_PATH: &str = "/.well-known/agent-card.json";
/// Path of the plain-text guide for agents.
pub const LLMS_PATH: &str = "/llms.txt";
/// Path of the OpenAPI document.
pub const OPENAPI_PATH: &str = "/api/v1/openapi.json";
/// Path of the OAuth protected resource metadata of [`MCP_PATH`].
pub const MCP_RESOURCE_METADATA_PATH: &str = "/.well-known/oauth-protected-resource/mcp";
/// Path of the OAuth authorization server metadata.
pub const AS_METADATA_PATH: &str = "/.well-known/oauth-authorization-server";

/// Display name of the service.
pub const SERVICE_NAME: &str = "Bookmarks";
/// Technical name (MCP `serverInfo.name`, UTCP manual name).
pub const SERVER_NAME: &str = "bookmarks";
/// Version of the agent interface (the crate version).
pub const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the service is and how an agent uses it: the MCP `instructions`,
/// the A2A card description and the top of `/llms.txt`. The tool
/// descriptions add the details.
pub const INSTRUCTIONS: &str = "Bookmarks is one person's board of saved links: each bookmark \
    has a URL, a title, a description, one category and tags. Reading is public: \
    search_bookmarks finds words in titles and descriptions, list_bookmarks pages through the \
    newest (filter by a category slug from list_categories), get_bookmark reads one by id or \
    slug, and export_okf returns the whole board as an Open Knowledge Format bundle. Writing \
    needs the owner's token: save_bookmark needs only a url (title, description and category \
    are filled in from the page and an AI pick, and saving a known URL updates it), \
    update_bookmark, delete_bookmark, create_category and update_category. MCP clients get the \
    token through OAuth (the server answers 401 with resource_metadata); REST and UTCP callers \
    send a personal access token made by the owner at /admin/tokens as \
    `Authorization: Bearer bkm_…`. Errors carry a stable code and a message that says what to \
    fix. About 60 calls per minute per client.";

/// Wrap a root schema in an outer object (`wrap` builds it around the inner
/// schema). The inner `$defs` move to the outer root, so `#/$defs/…`
/// references stay valid; `$schema` is dropped from the inner part.
#[must_use]
pub fn nest_schema(schema: &Value, wrap: impl FnOnce(Value) -> Value) -> Value {
    let mut inner = schema.clone();
    let defs = inner.as_object_mut().and_then(|o| {
        o.remove("$schema");
        o.remove("$defs")
    });
    let mut outer = wrap(inner);
    if let (Some(defs), Some(obj)) = (defs, outer.as_object_mut()) {
        obj.insert("$defs".into(), defs);
    }
    outer
}

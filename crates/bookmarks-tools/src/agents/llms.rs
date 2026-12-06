//! `/llms.txt`: a plain-text guide for agents (llmstxt.org layout: H1,
//! blockquote summary, details, H2 link lists), generated from the
//! registry so a new tool appears by itself.

use std::fmt::Write;

use serde_json::Value;

use super::{
    AGENT_CARD_PATH, INSTRUCTIONS, LLMS_PATH, MCP_PATH, MCP_RESOURCE_METADATA_PATH, OPENAPI_PATH,
    PROTOCOL_VERSIONS, SERVER_NAME, SERVICE_NAME, TOKEN_VARIABLE, UTCP_PATH,
};
use crate::TOOLS;
use crate::def::{Method, RestInput, Scope, ToolDef};
use crate::rest::MAX_BODY_BYTES;

/// The guide, with URLs on `origin`.
#[must_use]
pub fn llms_txt(origin: &str) -> String {
    let mut out = String::new();
    // Writing to a String cannot fail.
    let _ = write_guide(&mut out, origin);
    out
}

fn write_guide(out: &mut String, origin: &str) -> std::fmt::Result {
    writeln!(out, "# {SERVICE_NAME}\n")?;
    writeln!(
        out,
        "> A personal board of saved links that people and AI agents can search and add to. \
         Reads are public; writes need the owner's token.\n"
    )?;
    writeln!(out, "{INSTRUCTIONS}\n")?;
    writeln!(out, "## Interfaces\n")?;
    writeln!(
        out,
        "- [MCP server]({origin}{MCP_PATH}): Streamable HTTP, stateless, JSON responses. \
         Protocol versions {}. Write tools answer HTTP 401 with \
         `WWW-Authenticate: Bearer resource_metadata=\"{origin}{MCP_RESOURCE_METADATA_PATH}\"`, \
         so the client starts OAuth. Add it to Claude Code with \
         `claude mcp add --transport http {SERVER_NAME} {origin}{MCP_PATH}`.",
        PROTOCOL_VERSIONS.join(", ")
    )?;
    writeln!(
        out,
        "- [UTCP manual]({origin}{UTCP_PATH}): HTTP call templates for every tool. POST and \
         PATCH tools take their JSON input in the `body` argument; write tools read the \
         personal access token from the variable `{TOKEN_VARIABLE}`."
    )?;
    writeln!(
        out,
        "- [OpenAPI 3.1]({origin}{OPENAPI_PATH}): the REST API. Answers are \
         {{\"success\": true, \"data\": …}} or {{\"success\": false, \"error\": {{\"code\", \"message\"}}}}."
    )?;
    writeln!(
        out,
        "- [A2A agent card]({origin}{AGENT_CARD_PATH}): skills = the tools below."
    )?;
    writeln!(out, "- [This guide]({origin}{LLMS_PATH})\n")?;
    writeln!(out, "## Tools\n")?;
    for tool in &TOOLS {
        write_tool(out, tool, origin)?;
    }
    writeln!(out, "## Errors and limits\n")?;
    writeln!(
        out,
        "- Error codes: invalid_json, invalid_request, invalid_url, unsupported_url_scheme (and \
         the other field rules), unauthorized, invalid_token, insufficient_scope, not_found, \
         category_not_found, conflict, method_not_allowed, payload_too_large, rate_limited, \
         internal_error. The message says what to change.\n\
         - Unknown input fields are refused (invalid_request), so a typo is never dropped silently.\n\
         - About 60 calls per minute per client (HTTP 429, code rate_limited; MCP counts every POST).\n\
         - Request bodies up to {} KiB.",
        MAX_BODY_BYTES / 1024
    )
}

fn write_tool(out: &mut String, tool: &ToolDef, origin: &str) -> std::fmt::Result {
    writeln!(out, "### {}\n", tool.name)?;
    writeln!(out, "{}\n", tool.description)?;
    let example = tool.example_input();
    let mut path = tool.rest.path.to_owned();
    let mut body = example.clone();
    for p in tool.rest.path_params {
        let value = example
            .get(p.name)
            .map_or_else(|| p.example.to_owned(), plain);
        path = path.replace(&format!("{{{}}}", p.name), &value);
        if let Some(obj) = body.as_object_mut() {
            obj.remove(p.name);
        }
    }
    let url = format!("{origin}{path}");
    let auth = if tool.scope == Scope::Write {
        " -H \"Authorization: Bearer ${BOOKMARKS_TOKEN}\""
    } else {
        ""
    };
    let method = match tool.rest.method {
        Method::Get => String::new(),
        m => format!(" -X {}", m.as_str()),
    };
    let curl = match tool.rest.input {
        RestInput::JsonBody => {
            format!("curl -s{method} '{url}'{auth} -H 'content-type: application/json' -d '{body}'")
        }
        RestInput::Query(params) => {
            let pairs: Vec<(&str, String)> = params
                .iter()
                .filter_map(|p| example.get(p.name).map(|v| (p.name, plain(v))))
                .collect();
            let query: String = form_urlencoded::Serializer::new(String::new())
                .extend_pairs(pairs)
                .finish();
            let sep = if query.is_empty() { "" } else { "?" };
            format!("curl -s{method} '{url}{sep}{query}'{auth}")
        }
    };
    let scope = match tool.scope {
        Scope::Public => "public",
        Scope::Write => "needs the owner's write token",
    };
    writeln!(
        out,
        "REST: `{} {}` ({scope})\n",
        tool.rest.method.as_str(),
        tool.rest.path
    )?;
    writeln!(out, "```sh\n{curl}\n```\n")?;
    writeln!(
        out,
        "MCP `tools/call` params:\n\n```json\n{{\"name\": \"{}\", \"arguments\": {example}}}\n```\n",
        tool.name
    )
}

/// A JSON scalar as plain text (strings without quotes).
fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

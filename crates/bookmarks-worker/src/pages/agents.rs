//! `GET /agents` (ticket 09): "Use with your AI", a public page on how to
//! connect Claude, ChatGPT, Cursor, VS Code, UTCP agents, plain REST and
//! the CLI, plus pointers to the bookmarklet, the iOS Shortcut and tokens.
//!
//! Every address on it is the request's own origin, so a self-hosted copy
//! shows its own URLs. The tool table comes from the registry
//! ([`bookmarks_tools::TOOLS`]); the snippets are in [`snippets`].

mod snippets;

use askama::Template;
use bookmarks_tools::agents::{
    LLMS_PATH, MCP_PATH, OPENAPI_PATH, SERVER_NAME, TOKEN_VARIABLE, UTCP_PATH,
};
use bookmarks_tools::{Scope, TOOLS, ToolDef};

use super::theme;

/// Path of the page.
pub const PATH: &str = "/agents";

/// One registry tool, as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    /// The tool name (`search_bookmarks`).
    pub name: &'static str,
    /// The first sentence of the tool's description, split at its
    /// `code spans`.
    pub summary: Vec<Part>,
    /// True when only the owner may call it.
    pub write: bool,
    /// The REST route (`GET /api/v1/search`).
    pub route: String,
}

/// A run of text; `code` for a `code span` of the description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// True inside backticks.
    pub code: bool,
    /// The text, without the backticks.
    pub text: String,
}

/// A client's copy-paste snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    /// Element id (the copy button names it).
    pub id: &'static str,
    /// What the snippet is, above the box.
    pub label: &'static str,
    /// The text.
    pub text: String,
    /// True for shell commands and code: lines keep their breaks and a
    /// narrow screen scrolls them sideways.
    pub scroll: bool,
}

/// The page.
#[derive(Template)]
#[template(path = "agents.html")]
pub struct AgentsPage {
    /// This site's origin (`https://host[:port]`).
    pub origin: String,
    /// `<origin>/mcp`.
    pub mcp_url: String,
    /// The registry's tools.
    pub tools: Vec<ToolRow>,
    /// Snippets by client, in page order.
    pub claude_code: Snippet,
    /// Cursor's `mcp.json`.
    pub cursor: Snippet,
    /// VS Code's MCP config.
    pub vscode: Snippet,
    /// A UTCP client in Python.
    pub utcp: Snippet,
    /// A public read with curl.
    pub curl_read: Snippet,
    /// An owner write with curl and a token.
    pub curl_write: Snippet,
    /// Installing the CLI.
    pub cli_install: Snippet,
    /// Using the CLI.
    pub cli_use: Snippet,
    /// Name of the MCP server in client configs (`bookmarks`).
    pub server_name: &'static str,
    /// Paths of the discovery documents.
    pub utcp_path: &'static str,
    /// `/api/v1/openapi.json`.
    pub openapi_path: &'static str,
    /// `/llms.txt`.
    pub llms_path: &'static str,
    /// The environment variable UTCP and the CLI read the token from.
    pub token_variable: &'static str,
    /// The footer's theme name before the script runs.
    pub theme_label: &'static str,
}

/// The page for the site at `origin`.
#[must_use]
pub fn page(origin: &str) -> AgentsPage {
    let mcp_url = format!("{origin}{MCP_PATH}");
    AgentsPage {
        origin: origin.to_owned(),
        tools: TOOLS.iter().map(row).collect(),
        claude_code: snippets::claude_code(&mcp_url),
        cursor: snippets::cursor(&mcp_url),
        vscode: snippets::vscode(&mcp_url),
        utcp: snippets::utcp_python(origin),
        curl_read: snippets::curl_read(origin),
        curl_write: snippets::curl_write(origin),
        cli_install: snippets::cli_install(),
        cli_use: snippets::cli_use(origin),
        mcp_url,
        server_name: SERVER_NAME,
        utcp_path: UTCP_PATH,
        openapi_path: OPENAPI_PATH,
        llms_path: LLMS_PATH,
        token_variable: TOKEN_VARIABLE,
        theme_label: theme::DEFAULT_LABEL,
    }
}

fn row(t: &ToolDef) -> ToolRow {
    ToolRow {
        name: t.name,
        summary: code_spans(&first_sentence(t.description)),
        write: t.scope == Scope::Write,
        route: format!("{} {}", t.rest.method.as_str(), t.rest.path),
    }
}

/// The text up to and including the first full stop that ends a sentence.
fn first_sentence(text: &str) -> String {
    let end = text
        .match_indices(". ")
        .map(|(i, _)| i + 1)
        .next()
        .unwrap_or(text.len());
    text[..end].trim().to_owned()
}

/// Split `text` at backticks: odd runs are code spans.
fn code_spans(text: &str) -> Vec<Part> {
    text.split('`')
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(i, t)| Part {
            code: i % 2 == 1,
            text: t.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sentence_stops_at_the_first_full_stop() {
        assert_eq!(first_sentence("One. Two. Three"), "One.");
        assert_eq!(first_sentence("Only one."), "Only one.");
        assert_eq!(first_sentence("No stop"), "No stop");
    }

    #[test]
    fn backticks_become_code_spans() {
        let parts = code_spans("By `id` or `slug`.");
        let got: Vec<_> = parts.iter().map(|p| (p.code, p.text.as_str())).collect();
        assert_eq!(
            got,
            [
                (false, "By "),
                (true, "id"),
                (false, " or "),
                (true, "slug"),
                (false, ".")
            ]
        );
    }

    #[test]
    fn every_registry_tool_is_listed() {
        let p = page("https://bookmarks.test");
        let names: Vec<_> = p.tools.iter().map(|t| t.name).collect();
        let registry: Vec<_> = TOOLS.iter().map(|t| t.name).collect();
        assert_eq!(names, registry);
        assert!(p.tools.iter().all(|t| !t.summary.is_empty()));
        assert_eq!(p.mcp_url, "https://bookmarks.test/mcp");
    }
}

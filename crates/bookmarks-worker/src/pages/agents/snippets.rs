//! The copy-paste snippets of `/agents`. Client setup steps were checked
//! against each client's docs on 2026-12-06 (the links on the page); update
//! the steps in `templates/agents.html` and these snippets together when a
//! client changes.

use bookmarks_tools::agents::{SERVER_NAME, TOKEN_VARIABLE, UTCP_MANUAL_NAME, UTCP_PATH};
use serde_json::json;

use super::Snippet;

/// How to install the CLI (ticket 10).
///
/// OWNER: until the first CLI release exists this is the build from
/// source (the page links the README's "Command line" section for
/// Homebrew and downloads). When GitHub Releases and the Homebrew tap are
/// published (docs/RUNBOOK.md, "Release the CLI"), replace it with
/// `brew install adusingi/tap/bookmarks`.
const CLI_INSTALL: &str =
    "cargo install --locked --git https://github.com/adusingi/bookmarks bookmarks-cli";

fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// `claude mcp add` for Claude Code.
#[must_use]
pub fn claude_code(mcp_url: &str) -> Snippet {
    Snippet {
        id: "snippet-claude-code",
        label: "Command",
        text: format!("claude mcp add --transport http {SERVER_NAME} {mcp_url}"),
        scroll: true,
    }
}

/// Cursor's `mcp.json`.
#[must_use]
pub fn cursor(mcp_url: &str) -> Snippet {
    Snippet {
        id: "snippet-cursor",
        label: "mcp.json",
        text: pretty(&json!({ "mcpServers": { SERVER_NAME: { "url": mcp_url } } })),
        scroll: true,
    }
}

/// VS Code's MCP config.
#[must_use]
pub fn vscode(mcp_url: &str) -> Snippet {
    Snippet {
        id: "snippet-vscode",
        label: "mcp-config.json or .mcp.json",
        text: pretty(&json!({
            "mcpServers": { SERVER_NAME: { "type": "http", "url": mcp_url } }
        })),
        scroll: true,
    }
}

/// A python-utcp client that searches, and saves with a token.
#[must_use]
pub fn utcp_python(origin: &str) -> Snippet {
    let name = UTCP_MANUAL_NAME;
    Snippet {
        id: "snippet-utcp",
        label: "Python",
        text: format!(
            r#"import asyncio
from utcp.utcp_client import UtcpClient

async def main():
    client = await UtcpClient.create(config={{
        "manual_call_templates": [{{
            "name": "{name}", "call_template_type": "http",
            "url": "{origin}{UTCP_PATH}", "http_method": "GET"}}],
        # Only the owner's tools (save_bookmark, …) need a token.
        "variables": {{"{name}_{TOKEN_VARIABLE}": "bkm_…"}}}})
    found = await client.call_tool("{name}.search_bookmarks", {{"q": "rust"}})
    print(found["data"])
    await client.call_tool("{name}.save_bookmark",
                           {{"body": {{"url": "https://example.com/"}}}})

asyncio.run(main())"#
        ),
        scroll: true,
    }
}

/// A public read with curl.
#[must_use]
pub fn curl_read(origin: &str) -> Snippet {
    Snippet {
        id: "snippet-curl-read",
        label: "Search (public)",
        text: format!("curl -s '{origin}/api/v1/search?q=rust&limit=5'"),
        scroll: true,
    }
}

/// An owner write with curl and a personal access token.
#[must_use]
pub fn curl_write(origin: &str) -> Snippet {
    Snippet {
        id: "snippet-curl-write",
        label: "Save (owner token)",
        text: format!(
            "curl -s -X POST {origin}/api/v1/bookmarks \\\n  \
             -H 'Authorization: Bearer bkm_…' \\\n  \
             -H 'content-type: application/json' \\\n  \
             -d '{{\"url\":\"https://example.com/\"}}'"
        ),
        scroll: true,
    }
}

/// Installing the CLI.
#[must_use]
pub fn cli_install() -> Snippet {
    Snippet {
        id: "snippet-cli-install",
        label: "Install",
        text: CLI_INSTALL.to_owned(),
        scroll: true,
    }
}

/// A few CLI commands against this site.
#[must_use]
pub fn cli_use(origin: &str) -> Snippet {
    Snippet {
        id: "snippet-cli-use",
        label: "Use",
        text: format!(
            "export BOOKMARKS_SERVER={origin}\n\
             bookmarks search rust\n\
             bookmarks login                # paste a write token from /admin/tokens\n\
             bookmarks save https://example.com/"
        ),
        scroll: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_use_the_origin_and_parse() {
        let mcp = "https://b.test/mcp";
        let c: serde_json::Value = serde_json::from_str(&cursor(mcp).text).unwrap();
        assert_eq!(c["mcpServers"]["bookmarks"]["url"], mcp);
        let v: serde_json::Value = serde_json::from_str(&vscode(mcp).text).unwrap();
        assert_eq!(v["mcpServers"]["bookmarks"]["type"], "http");
        assert!(
            utcp_python("https://b.test")
                .text
                .contains("\"https://b.test/utcp\"")
        );
        assert!(
            utcp_python("https://b.test")
                .text
                .contains("bookmarks_BOOKMARKS_TOKEN")
        );
        assert_eq!(
            claude_code(mcp).text,
            "claude mcp add --transport http bookmarks https://b.test/mcp"
        );
    }
}

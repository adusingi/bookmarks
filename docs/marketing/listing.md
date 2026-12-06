---
type: Listing Copy
title: Registry and directory listing
description: The MCP Registry entry (server.json) and the short and long texts for MCP directories that read it or take submissions.
tags: [marketing, mcp-registry, listing]
timestamp: 2026-12-06T15:11:58+09:00
---

# Registry and directory listing

## Official MCP Registry

The entry is [`server.json`](/server.json); `tests/registry.rs` validates it against
the registry schema. Publishing is the owner's step (RUNBOOK, "Publish to the MCP
Registry").

- **Name:** `com.mobayilo/bookmarks`
- **Title:** Bookmarks (bookmarks.mobayilo.com)
- **Description (≤ 100 characters):** Search, read and save links on a personal
  bookmarks board. Reads are public; saving uses OAuth.
- **Remote:** Streamable HTTP, `https://bookmarks.mobayilo.com/mcp`
- **Website:** `https://bookmarks.mobayilo.com/agents`

Many directories (PulseMCP, Glama, mcp.so and others) import from the official
registry, so publish there first and submit elsewhere only where an entry does not
appear after a few days.

## Short text (directories with a tagline field)

> Your bookmarks, open to your AI: search, read and save links over MCP with OAuth.
> Open source; self-host on Cloudflare's free plan.

## Long text

> Bookmarks is a small, open-source board for the links you save while you read.
> Save a page with a bookmarklet or the iOS Share Sheet; Bookmarks reads its title
> and description and picks a category. Your AI assistant can then search, read
> and save bookmarks through MCP (Streamable HTTP, OAuth 2.1), UTCP or a REST API
> with OpenAPI — all generated from one tool registry. Reading is public; writing
> needs the owner. It runs as one Rust Worker with D1 on your own Cloudflare
> account, and every bookmark is an Open Knowledge Format concept you can export.

**Tools:** list_bookmarks, search_bookmarks, get_bookmark, list_categories,
export_okf (public); save_bookmark, update_bookmark, delete_bookmark,
create_category, update_category (owner).

**Tags:** bookmarks, read-later, knowledge, productivity, cloudflare, rust, oauth.

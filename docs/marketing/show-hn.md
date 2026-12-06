---
type: Launch Post
title: Show HN post
description: Title, URL and first comment for a Show HN launch of Bookmarks.
tags: [marketing, launch, hacker-news]
timestamp: 2026-12-06T15:11:58+09:00
---

# Show HN

Rules: https://news.ycombinator.com/showhn.html — people must be able to try it now.
They can: connect any MCP client to the live board and search it without an account,
or deploy their own copy. Post on a weekday morning, US Eastern time, and stay to
answer comments for the first hours. Do not ask anyone to upvote.

**Title (≤ 80 characters):**

> Show HN: Bookmarks – a self-hosted link board your AI can search and save to

**URL:** `https://github.com/adusingi/bookmarks`

**First comment:**

> I save links while I read and never find them again. I do remember the topic, so
> I wanted to ask my assistant instead: "what did I save about D1?", "save this
> under Japan".
>
> Bookmarks is one Rust Cloudflare Worker with D1 (the free plan is enough). You
> save with a bookmarklet or the iOS Share Sheet; it reads the page's title and
> description and picks a category with your own Anthropic or OpenAI key (or files
> it under "other" without one).
>
> For agents there is MCP over Streamable HTTP with a built-in OAuth 2.1 server
> (PKCE, client ID metadata documents, dynamic registration), a UTCP manual, REST
> with OpenAPI 3.1, an A2A card and llms.txt. All of them come from one tool
> registry, and drift tests fail when they disagree. Reads are public, writes need
> the owner: OAuth for MCP clients, revocable personal tokens for scripts and the
> CLI.
>
> Things that may interest HN: the pages are server-rendered with askama and about
> 7 kB of TypeScript (no React, no WASM in the browser); every bookmark is an Open
> Knowledge Format concept, so the export is a folder of Markdown files; usage
> metrics go to Workers Analytics Engine with only surface, tool, status and
> latency.
>
> Try it with Claude Code against my board:
> `claude mcp add --transport http bookmarks https://bookmarks.mobayilo.com/mcp`
> Setup for other clients: https://bookmarks.mobayilo.com/agents
>
> I would like feedback on the OAuth flow with your MCP client, and on what you
> would want the agent to do with your saved links.

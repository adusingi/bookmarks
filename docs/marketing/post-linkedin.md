---
type: Launch Post
title: LinkedIn post
description: A LinkedIn launch post about Bookmarks as an agent-ready app, with the lessons of building one registry for MCP, UTCP and REST.
tags: [marketing, launch, linkedin]
timestamp: 2026-12-06T15:11:58+09:00
---

# LinkedIn

Attach `agents-mobayilo-1440.webp` and `board-footer-solarized-light-1440.webp`
(PNG). Put the links in the post (not in a comment); LinkedIn shows a preview of the
first one.

---

I rebuilt my bookmarks app so that my AI assistant can use it.

The problem: I save links while I read, and weeks later I cannot find them. I do
remember the topic. So now I ask Claude: "What did I save about D1 last month?"
or "Save this page under Japan." It works, because Bookmarks speaks the protocols
assistants use.

What I learned building it:

1. Write each tool once. One registry in Rust generates the MCP tools, the UTCP
   manual, the REST routes with OpenAPI, an A2A card and llms.txt. Tests fail when
   they drift apart.
2. Keep humans and machines apart. I sign in with a magic link; agents get OAuth 2.1
   (MCP) or a personal token with read or write scope, and I can revoke each one.
3. Reads can be public, writes cannot. Anyone's assistant can search my board;
   only mine can change it.
4. Measure without spying. Each call records only the surface, the tool, the status
   and the latency. No URLs, no queries, no IP addresses.

It is one Rust Worker and one D1 database on Cloudflare's free plan, and it is open
source. Connect your assistant: https://bookmarks.mobayilo.com/agents
Run your own: https://github.com/adusingi/bookmarks

#MCP #AIagents #Rust #Cloudflare #OpenSource

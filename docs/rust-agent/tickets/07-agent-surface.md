---
type: Ticket
title: "07 — Agent surface: UTCP, MCP, agent card, llms.txt"
description: Make Bookmarks callable and discoverable by agents through UTCP, MCP (Streamable HTTP), an A2A agent card and llms.txt, all generated from the tool registry.
ticket_type: feature
status: todo
blocked_by: [02, 06]
branch: feat/agent-surface
timestamp: 2026-12-06T10:36:31+09:00
---

# 07 — Agent surface: UTCP, MCP, agent card, llms.txt

Part of [the map](/docs/rust-agent/map.md) (D4, D7).

## Scope

- Follow world-time's `crates/meet-worker/src/{agents,mcp}` patterns; read the current specs.
- `/mcp`: stateless Streamable HTTP, current revision + the older `initialize` handshake.
  Public tools work without auth; write tools return an auth error that points the client to
  OAuth (06). Results carry text and `structuredContent`. Origin check.
- `/utcp` (UTCP 1.x): `http` call templates on the request's origin, a header that marks UTCP
  calls for metrics, and bearer auth for write tools.
- `/.well-known/agent-card.json` (A2A), `/llms.txt`, discovery `<link>` tags in the board HTML.
- Same rate limit as `/api/v1`.

## Done when

- [ ] Drift test: REST, OpenAPI, UTCP, MCP and the card list the same tools and schemas
- [ ] MCP Inspector and the official MCP SDK: list tools, search, and save (with OAuth)
- [ ] python-utcp registers `/utcp` and calls `search_bookmarks` and `save_bookmark` (with a PAT)
- [ ] JSON-RPC errors correct for bad input, unknown tool, bad method, missing auth
- [ ] `cargo` checks green

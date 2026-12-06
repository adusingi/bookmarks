---
type: Ticket
title: "07 — Agent surface: UTCP, MCP, agent card, llms.txt"
description: Make Bookmarks callable and discoverable by agents through UTCP, MCP (Streamable HTTP), an A2A agent card and llms.txt, all generated from the tool registry.
ticket_type: feature
status: done
blocked_by: [02, 06]
branch: feat/agent-surface
timestamp: 2026-12-06T13:35:00+09:00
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

- [x] Drift test: REST, OpenAPI, UTCP, MCP and the card list the same tools and schemas
- [x] MCP Inspector and the official MCP SDK: list tools, search, and save (with OAuth)
- [x] python-utcp registers `/utcp` and calls `search_bookmarks` and `save_bookmark` (with a PAT)
- [x] JSON-RPC errors correct for bad input, unknown tool, bad method, missing auth
- [x] `cargo` checks green

## Outcome (2026-12-06)

- `POST /mcp`: stateless, JSON responses, MCP **2026-07-28** plus the legacy
  `initialize` handshake (2025-11-25, 2025-06-18, 2025-03-26). Tools from
  the registry, called through the REST handlers; text + `structuredContent`.
- `GET /utcp` (UTCP 1.0), `/.well-known/agent-card.json` (A2A 1.0),
  `/llms.txt`: built by `bookmarks_tools::agents`; drift tests in
  `crates/bookmarks-tools/tests/drift.rs` and `crates/bookmarks-worker/tests/agent_drift.rs`.
- Every tool input refuses unknown fields (the ticket 02 follow-up), on REST,
  MCP and UTCP.
- Real clients against `wrangler dev` + local D1: MCP Inspector CLI (list,
  search, save with a PAT; a save without a token makes it start OAuth; a
  read token gets "Insufficient scope"); `@modelcontextprotocol/sdk` 1.32.2
  (list, search, 401 without a token, save with a PAT, save after OAuth run
  by the SDK: 401 → protected resource metadata → registration → PKCE →
  consent → token); `@modelcontextprotocol/client` 2.4.0 (modern
  2026-07-28 and legacy); python-utcp 1.2.0 + utcp-http 1.1.15 (register,
  search, save, update, get, export, unknown field 400, no token refused).
  The scripts stayed in a scratch folder (world-time keeps similar ones in
  `scripts/agent-smoke/`; ticket 08 can add them to CI).
- Not done here: the discovery `<link>` tags in the board HTML (ticket 03
  owns the templates; the exact tags are in the worker README for the CTO).

### Decisions

- **Auth on `/mcp` is bearer only.** The session cookie is ignored, so a
  page in a browser cannot use the owner's session through `/mcp`; this lets
  CORS stay open. A sent token must be valid even for public tools (the
  spec's "invalid tokens MUST receive 401").
- **Write tools fail at the HTTP level** (401/403 with the challenge), not
  as tool results, so clients start OAuth or step up. Tool failures
  (validation, not found, conflict) are `isError` results the model can fix.
- **New JSON-RPC codes** -31401, -31403, -31429 (auth, scope, rate limit):
  MCP 2026-07-28 reserves -32020..-32099 and asks for new codes outside the
  JSON-RPC range. Clients act on the HTTP status.
- **Batches are refused** (-32600): 2025-06-18 removed them and 2026-07-28
  has none; only 2025-03-26 had them.
- **Origin check**: own origin, loopback, and the optional
  `MCP_ALLOWED_ORIGINS` list; others get 403.
- **`export_okf` over UTCP** sends `Accept: application/json`, and the REST
  route then answers the JSON envelope (documented in OpenAPI too) instead
  of the zip.
- **UTCP auth** is `api_key` in `Authorization` with `Bearer ${BOOKMARKS_TOKEN}`
  on write tools only, so read-only use needs no variable.

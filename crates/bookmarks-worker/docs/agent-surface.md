---
type: Reference
title: "bookmarks-worker — agent surface"
description: MCP (/mcp), UTCP (/utcp), the A2A agent card, llms.txt and the discovery link tags, all generated from the tool registry.
timestamp: 2026-12-06T17:30:00+09:00
---

# bookmarks-worker — agent surface

Part of [the worker README](../README.md).

## Agent surface (ticket 07)

Every document is a view of the registry (`bookmarks_tools::agents`), with
URLs on the request's own origin. Drift tests:
`crates/bookmarks-tools/tests/drift.rs` (OpenAPI, UTCP, MCP and the card
list the same tools with the same input schemas) and `tests/agent_drift.rs`
(the served documents are those views; every UTCP route answers).

| Route | What |
|---|---|
| `POST /mcp` | MCP server, Streamable HTTP, stateless, JSON responses |
| `GET /utcp` | UTCP 1.0 manual: `http` call templates on `/api/v1` |
| `GET /.well-known/agent-card.json` | A2A 1.0 agent card: skills = tools; MCP, UTCP and OpenAPI as card extensions |
| `GET /llms.txt` | plain-text guide for agents (llmstxt.org) |

### MCP (`/mcp`)

- Revisions: **2026-07-28** (per-request `_meta`, `MCP-Protocol-Version` /
  `Mcp-Method` / `Mcp-Name` headers checked against the body, base64 form
  decoded, `server/discover`, `resultType`) and the older `initialize`
  handshake for **2025-11-25, 2025-06-18, 2025-03-26** (no header is read
  as 2025-03-26, as the spec allows). No session id is minted;
  `Mcp-Session-Id` and `Last-Event-ID` are ignored.
- Methods: `initialize` (legacy), `server/discover`, `ping`, `tools/list`
  (input and output schemas, `readOnlyHint`, `destructiveHint`,
  `idempotentHint`, `openWorldHint`), `tools/call` through the same
  `ToolDef::call` and backend as REST. Results carry the JSON as text
  content and as `structuredContent`; `export_okf` returns the files as JSON.
- Transport: one message per POST; notifications → 202; batches → -32600
  (no revision served after 2025-03-26 has them); GET, DELETE → 405.
- Auth: only `Authorization: Bearer` (PAT, or an OAuth token whose audience
  is `<origin>/mcp`); the session cookie is ignored. A token that is sent
  must be valid, even on a public tool (401 `invalid_token`). A write tool
  without a token → **HTTP 401** with `WWW-Authenticate: Bearer
  resource_metadata="<origin>/.well-known/oauth-protected-resource/mcp"`,
  so clients start OAuth; a read token → **403** with
  `error="insufficient_scope", scope="read write"`.
- Origin check (DNS rebinding): a browser `Origin` must be this site,
  `localhost`/`127.0.0.1`/`[::1]` (any port), or listed in
  `MCP_ALLOWED_ORIGINS`; else 403. CORS: the origin is echoed (`*` without
  one), `Authorization`, `MCP-Protocol-Version`, `Mcp-Method`, `Mcp-Name`,
  `Mcp-Session-Id` allowed, `WWW-Authenticate` exposed.
- Every POST counts against `API_RATE_LIMITER`; bodies over 64 KiB → 413.

| Case | HTTP | JSON-RPC `error.code` |
|---|---|---|
| Body is not JSON | 400 | -32700 |
| Batch, missing `jsonrpc`/`method`, `id: null` | 400 | -32600 |
| Unknown method | 200 legacy / 404 modern | -32601 |
| Unknown tool, `params` or `arguments` not an object, no tool name, modern `_meta` incomplete | 200 legacy / 400 modern | -32602 |
| Header missing or not matching the body (modern) | 400 | -32020 |
| Unsupported protocol version | 400 | -32022 (with `data.supported`) |
| No token / bad token on a write tool | 401 + challenge | -31401 (`data.code`) |
| Read token on a write tool | 403 + challenge | -31403 |
| Rate limited | 429 + `Retry-After` | -31429 |
| Tool failure (bad input, unknown field, not found, conflict) | 200 | result with `isError: true` and `code: message` text |

The auth and rate-limit codes are outside the JSON-RPC reserved range, as
MCP 2026-07-28 asks for new codes; clients act on the HTTP status.

```sh
B=http://localhost:8787
curl -s $B/mcp -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
curl -s $B/mcp -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search_bookmarks","arguments":{"q":"d1"}}}'
curl -si $B/mcp -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"save_bookmark","arguments":{"url":"https://example.com/"}}}'
# 401 + WWW-Authenticate: Bearer resource_metadata="…/.well-known/oauth-protected-resource/mcp"
curl -s $B/mcp -H "$T" -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"save_bookmark","arguments":{"url":"https://example.com/"}}}'

npx -y @modelcontextprotocol/inspector --cli $B/mcp --transport http --method tools/list
npx -y @modelcontextprotocol/inspector --cli $B/mcp --transport http \
  --header "Authorization: Bearer bkm_…" --method tools/call \
  --tool-name save_bookmark --tool-arg url=https://developers.cloudflare.com/d1/
```

**Add it to Claude.** Claude Code: `claude mcp add --transport http
bookmarks https://bookmarks.mobayilo.com/mcp`, then `/mcp` → authenticate
(the browser opens the consent page; sign in as the owner and press Allow).
Claude (web and desktop): Settings → Connectors → Add custom connector →
URL `https://bookmarks.mobayilo.com/mcp`; Claude runs OAuth the same way.
Without OAuth, a client that can send headers may use a personal access
token: `claude mcp add --transport http bookmarks <url>/mcp --header
"Authorization: Bearer bkm_…"`.

### UTCP (`/utcp`)

- `utcp_version` 1.0.0, one manual named `bookmarks`. Each tool's
  `tool_call_template` is `http` on its `/api/v1` route; `{id}` is filled
  from the `id` argument; GET and DELETE send the other arguments as the
  query; POST and PATCH send the `body` argument as JSON (`body_field`).
- Every template sends `X-Bookmarks-Surface: utcp`, so metrics (ticket 09)
  can count UTCP calls apart from other REST calls.
- Write tools declare `auth: {auth_type: api_key, var_name: Authorization,
  api_key: "Bearer ${BOOKMARKS_TOKEN}"}`. python-utcp namespaces variables
  by manual name: set `bookmarks_BOOKMARKS_TOKEN` (client `variables` or
  the environment) to a personal access token. Read tools need nothing.
- `export_okf` sends `Accept: application/json`; the REST route then
  answers the JSON envelope instead of the zip.

```python
client = await UtcpClient.create(config={
    "manual_call_templates": [{"name": "bookmarks", "call_template_type": "http",
                               "url": "https://bookmarks.mobayilo.com/utcp", "http_method": "GET"}],
    "variables": {"bookmarks_BOOKMARKS_TOKEN": "bkm_…"},
})
await client.call_tool("bookmarks.search_bookmarks", {"q": "d1"})
await client.call_tool("bookmarks.save_bookmark", {"body": {"url": "https://example.com/"}})
```

### Agent card and llms.txt

```sh
curl -s $B/.well-known/agent-card.json
curl -s $B/llms.txt
```

The card (A2A 1.0, `a2a.proto` JSON names) has an empty
`supportedInterfaces` (there is no A2A endpoint), the three interfaces as
`capabilities.extensions`, `securitySchemes` (`personalToken` bearer,
`oauth` authorization code + PKCE with the AS metadata URL) and
`securityRequirements` on each write skill.

### Discovery `<link>` tags (in `templates/base.html`, every page; tested in `tests/pages.rs`)

```html
<link rel="alternate" type="text/plain" title="Guide for AI agents" href="/llms.txt">
<link rel="service-desc" type="application/openapi+json" title="Bookmarks API (OpenAPI 3.1)" href="/api/v1/openapi.json">
<link rel="alternate" type="application/json" title="UTCP manual" href="/utcp">
<link rel="alternate" type="application/json" title="A2A agent card" href="/.well-known/agent-card.json">
<link rel="mcp-server" href="/mcp">
```

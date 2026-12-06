---
type: Runbook
title: "RUNBOOK — usage metrics and MCP Registry"
description: Analytics Engine queries for calls per surface and tool, and the owner steps to publish Bookmarks to the MCP Registry.
timestamp: 2026-12-06T17:30:00+09:00
---

# RUNBOOK — usage metrics and MCP Registry

Part of [the RUNBOOK](../RUNBOOK.md).

## Usage metrics (ticket 09)

Every API call writes one Workers Analytics Engine data point (binding
`BOOKMARKS_USAGE`; dataset `bookmarks_usage`, the preview Worker writes to
`bookmarks_usage_preview`). Columns, all fixed words or numbers, never a URL,
title, query, IP, user agent or token:

| Column | Meaning |
|---|---|
| `index1`, `blob1` | surface: `rest`, `utcp`, `mcp`, `cli`, `ui`, `bookmarklet`, `shortcut`, `legacy`, `discovery` |
| `blob2` | tool (`save_bookmark`, …), an MCP method (`tools/list`, …), a route name (`openapi`, `get_token_info`, `manual`, `weather`, …) or `unknown` |
| `blob3` | `ok` or `error` (HTTP ≥ 400, a JSON-RPC error, or an MCP tool result with `isError`) |
| `double1` | HTTP status |
| `double2` | latency in ms (the Workers clock moves only on I/O, so this is I/O time: D1, enrichment, AI) |

The first data point creates the dataset; there is nothing to create by hand. If a
deploy fails on the binding, turn Analytics Engine on once in the dashboard
(Storage & databases → Analytics Engine) and deploy again. A copy without the
binding writes nothing and works the same.

**Read token (owner, once).** My Profile → API Tokens → Create Custom Token:
*Account → Account Analytics → Read*, this account only. Then:

```bash
export CLOUDFLARE_ACCOUNT_ID=<account id>       # dashboard → Workers & Pages → right column
export CF_ANALYTICS_TOKEN=<the read token>
aq() {   # run one SQL query against the Analytics Engine SQL API
  curl -s "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/analytics_engine/sql" \
    -H "Authorization: Bearer $CF_ANALYTICS_TOKEN" --data-binary "$1"
}
```

Data points can be sampled at high volume: count with `SUM(_sample_interval)`, not
`count()`. Data is kept for three months.

```bash
# Calls per surface and tool, last 7 days
aq "SELECT blob1 AS surface, blob2 AS tool, SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY surface, tool ORDER BY calls DESC FORMAT JSON"

# Error rate per surface, last 7 days
aq "SELECT blob1 AS surface,
           SUM(if(blob3 = 'error', _sample_interval, 0)) / SUM(_sample_interval) AS error_rate,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY surface ORDER BY calls DESC FORMAT JSON"

# Latency p50 / p95 per tool (ms), last 7 days
aq "SELECT blob2 AS tool,
           quantileExactWeighted(0.5)(double2, _sample_interval) AS p50_ms,
           quantileExactWeighted(0.95)(double2, _sample_interval) AS p95_ms,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY tool ORDER BY calls DESC FORMAT JSON"

# Calls per day and surface, last 30 days
aq "SELECT toStartOfInterval(timestamp, INTERVAL '1' DAY) AS day, blob1 AS surface,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '30' DAY
    GROUP BY day, surface ORDER BY day, surface FORMAT JSON"
```

For the preview Worker, query `bookmarks_usage_preview`. How a surface is told
apart: `crates/bookmarks-worker/src/usage/classify.rs` (the UTCP manual, the CLI,
the admin and the Shortcut send `X-Bookmarks-Surface`; Shortcuts built before
ticket 09 lack the header and count as `rest`).

## Publish to the MCP Registry (owner, ticket 09)

The entry is `server.json` at the repo root: name `com.mobayilo/bookmarks`, remote
`streamable-http` at `https://bookmarks.mobayilo.com/mcp`. Publish after cutover
step 5 (the registry checks that the URL answers). Keys and tokens stay in the
password manager, never in git.

1. **Check the entry.** `pnpm registry:validate` fetches the schema that
   `server.json` names and runs `tests/registry.rs` (schema + name, version and URL
   match the Worker). It also runs in CI on the vendored copy.
2. **Prove the domain.** The `com.mobayilo/*` namespace needs a proof for
   `mobayilo.com`. If world-time's DNS proof is in place (a `v=MCPv1` TXT record on
   `mobayilo.com`, key `~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem`),
   reuse it:
   ```bash
   brew install mcp-publisher
   K=~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem
   dig +short TXT mobayilo.com | grep MCPv1          # must print the record
   mcp-publisher login dns --domain mobayilo.com \
     --private-key "$(openssl pkey -in $K -noout -text | sed -n '/priv:/,/pub:/p' | sed '1d;$d' | tr -d ' :\n')"
   ```
   **HTTP proof instead** (no DNS change; grants only `com.mobayilo.bookmarks/*`, so
   first set `"name": "com.mobayilo.bookmarks/bookmarks"` in `server.json` and in
   `tests/registry.rs`). OpenSSL 3+ is needed (LibreSSL has no Ed25519):
   ```bash
   K=~/.config/mobayilo/mcp-registry/bookmarks-ed25519.pem
   mkdir -p "$(dirname $K)" && openssl genpkey -algorithm Ed25519 -out $K && chmod 600 $K
   echo "v=MCPv1; k=ed25519; p=$(openssl pkey -in $K -pubout -outform DER | tail -c 32 | base64)" \
     | pnpm exec wrangler secret put MCP_REGISTRY_AUTH
   curl -s https://bookmarks.mobayilo.com/.well-known/mcp-registry-auth   # the v=MCPv1 line
   mcp-publisher login http --domain bookmarks.mobayilo.com \
     --private-key "$(openssl pkey -in $K -noout -text | sed -n '/priv:/,/pub:/p' | sed '1d;$d' | tr -d ' :\n')"
   ```
   Without the secret the route answers 404, so a copy claims nothing.
3. **Publish.**
   ```bash
   mcp-publisher publish
   curl -s 'https://registry.modelcontextprotocol.io/v0/servers?search=com.mobayilo' | jq '.servers[].server.name'
   ```
   The login expires; log in again before each publish. For a new release, raise
   `version` in `server.json` and in `crates/bookmarks-tools/Cargo.toml` together (the
   test checks they match), deploy, then publish again.
4. **Launch.** Texts in `docs/marketing/` (index: `docs/marketing/index.md`). Before
   posting, connect one real client from https://bookmarks.mobayilo.com/agents.

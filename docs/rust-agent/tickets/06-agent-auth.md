---
type: Ticket
title: "06 — Agent auth: personal tokens + MCP OAuth"
description: Personal access tokens for REST, UTCP and the CLI, and an OAuth 2.1 authorization server in the Worker for MCP clients, per the current MCP authorization spec.
ticket_type: feature
status: done
blocked_by: [05]
branch: feat/agent-auth
timestamp: 2026-12-06T17:34:09+09:00
---

# 06 — Agent auth: personal tokens + MCP OAuth

Part of [the map](/docs/rust-agent/map.md) (D5).

## Scope

- **Personal access tokens:** made in the admin (name, scope `read`|`write`, optional expiry),
  shown once, stored as SHA-256 in D1, prefix `bkm_` for secret scanning, last-used time,
  revoke. `Authorization: Bearer` on `/api/v1` write routes.
- **MCP OAuth 2.1:** read the current MCP authorization spec and the RFCs it names first.
  The Worker is the authorization server and the resource server: protected resource metadata
  (`/.well-known/oauth-protected-resource`), authorization server metadata, the
  registration method(s) the current spec requires (client ID metadata documents and/or
  dynamic client registration), PKCE S256 only, consent page behind the owner session (05),
  short-lived access tokens + rotating refresh tokens, audience bound to `/mcp`, revoke in the admin.
  Check whether `workers-oauth-provider` patterns can be followed in Rust; do not add a JS Worker.
- `OwnerAuth` accepts: session (browser), PAT, or OAuth access token; it returns the scope.
  The dev token from 02 is removed. 401 responses carry the right `WWW-Authenticate`.

## Done when

- [x] Tests: wrong/expired/revoked token refused; read token cannot write; PKCE and redirect URI checks; refresh rotation (`tests/agent_pat.rs`, `agent_oauth.rs`, `agent_oauth_checks.rs`, `agent_cimd.rs`: also single-use codes, reuse revokes the family, audience mismatch, CIMD checks)
- [x] MCP Inspector completes the OAuth flow against `wrangler dev` (2026-12-06, see "Inspector result" below). Claude (custom connector) on production: the owner added it, signed in, searched and saved (2026-12-06). Before `/mcp` existed, the whole flow (register → consent with a session → token → refresh → reuse) was driven with curl against `wrangler dev` with local D1.
- [x] Tokens never appear in logs or analytics (no log line takes a token, code or secret; tests assert the log; tokens travel only in headers and bodies, never in URLs, except the authorization code in the client's redirect URL, as OAuth requires)
- [x] `cargo` checks green

## Decisions (worker, 2026-12-06)

- **Spec revision:** MCP authorization 2026-07-28 (DCR deprecated there, CIMD
  preferred). Both are served: CIMD for current clients, RFC 7591 for older
  ones (Claude and the MCP Inspector have used DCR).
- **Two protected resources:** `<origin>/mcp` (root and `/mcp` metadata) and
  `<origin>/api/v1` (`/.well-known/oauth-protected-resource/api/v1`). A token
  is bound to one; the other refuses it (RFC 8707). A missing `resource`
  means `/mcp`. PATs are not audience-bound.
- **Scopes** `read` and `write` (write implies read), the same names as PATs.
  No `scope` asks for `write`; the consent page offers "Allow read only".
- **Lifetimes:** code 10 min, access token 1 h, refresh token 30 days and
  rotated on every use; a rotated one presented again revokes the grant.
  A second use of a code revokes the grant it made.
- **Token prefixes** for secret scanning: `bkm_` (PAT), `bkma_` / `bkmr_`
  (OAuth), `bkmc_` (client id), `bkms_` (client secret). Only SHA-256 is stored.
- **Redirect URIs:** exact match; a loopback `http` URI (`127.0.0.1`,
  `[::1]`, `localhost`) may change port. Bad client or redirect → error page,
  never a redirect. Responses carry `iss` (RFC 9207).
- **CIMD fetch:** `https` URL with a path and a DNS host, 5 s, 16 KiB, cached
  10 min in D1; `global_fetch_strictly_public` keeps it off private
  addresses. Only `token_endpoint_auth_method: none` (no `private_key_jwt`).
- **DCR** is open (consent protects the owner) and rate limited by
  `AUTH_RATE_LIMITER`; confidential clients get a hashed secret.
- **Consent needs the session first**, so an anonymous caller cannot make
  the Worker fetch metadata documents. `safe_next` now allows 4096 bytes so
  long authorize URLs survive the login round trip.
- **CORS** is open on the metadata, register, token and revoke endpoints
  (browser clients); never on `/oauth/authorize` or `/admin/tokens`.

## Inspector result (2026-12-06)

MCP Inspector **2.18.0** web UI (`npx @modelcontextprotocol/inspector`,
client port 6290, proxy session token printed at start-up), driven by
Playwright (Chromium, headless) against `wrangler dev` 4.171.0 on
`http://127.0.0.1:8810` with a fresh local D1 (migrations applied),
`OWNER_EMAIL` and `ADMIN_PASSWORD` set and no ZeptoMail token. Server
added by hand: transport `streamable-http`, URL `http://127.0.0.1:8810/mcp`,
protocol era Legacy (the Inspector default, `2025-11-25` handshake).

| Step | Result |
|---|---|
| Connect, `initialize`, `tools/list` (10 tools) without a token | pass |
| `search_bookmarks` (`q=example`) without a token | pass (public tool, empty list) |
| `save_bookmark` without a token → 401 + `WWW-Authenticate` | pass: the Inspector starts OAuth itself (2.18.0 has no separate "auth" button; the 401 starts the flow) |
| `GET /.well-known/oauth-protected-resource/mcp`, `GET /.well-known/oauth-authorization-server` | pass (200) |
| `POST /oauth/register` (DCR, redirect `http://127.0.0.1:6290/oauth/callback`) | pass (201) |
| `GET /oauth/authorize` (PKCE S256, `resource=<origin>/mcp`, `scope=read write`) → `/login` | pass (303) |
| Sign in on `/login` with the password → back to the consent page | pass |
| Consent page (client id, "registered itself", redirect host `127.0.0.1`, loopback warning) → Allow | pass (303 to the Inspector callback with `code`, `state`, `iss`) |
| `POST /oauth/token` from the Inspector, then reconnect with the bearer token | pass ("Authorization complete") |
| `save_bookmark` with the OAuth token | pass (`created: true`, category `other`, no AI key) |
| `search_bookmarks` (`q=inspector`) finds it | pass (`total: 1`) |

No interoperability bug in the server: no Worker change was needed. The
Inspector's `GET /mcp` (notification stream) gets 405, which the
Streamable HTTP transport allows, and the Inspector goes on. No token,
code or secret appeared in the `wrangler dev` log. One Inspector finding,
not a bug: its "Schema portability" panel warns on nullable fields written
as `type: ["string", "null"]` (legal JSON Schema); a follow-up is in
`docs/TASKS.md`.

Screenshots: `docs/rust-agent/screenshots/after/inspector-oauth-connected.webp`
(connected, tools listed, search result), `inspector-oauth-consent.webp`
(the consent page), `inspector-oauth-save.webp` (the save result).

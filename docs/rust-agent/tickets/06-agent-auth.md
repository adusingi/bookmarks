---
type: Ticket
title: "06 — Agent auth: personal tokens + MCP OAuth"
description: Personal access tokens for REST, UTCP and the CLI, and an OAuth 2.1 authorization server in the Worker for MCP clients, per the current MCP authorization spec.
ticket_type: feature
status: done
blocked_by: [05]
branch: feat/agent-auth
timestamp: 2026-12-06T18:00:00+09:00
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
- [ ] Claude (custom connector) and MCP Inspector complete the OAuth flow against `wrangler dev` or a preview URL — not yet: both connect to an MCP endpoint, and `/mcp` is ticket 07; Claude also needs a public URL (08). The whole flow (register → consent with a session → token → refresh → reuse) was driven with curl against `wrangler dev` with local D1.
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

---
type: Ticket
title: "06 — Agent auth: personal tokens + MCP OAuth"
description: Personal access tokens for REST, UTCP and the CLI, and an OAuth 2.1 authorization server in the Worker for MCP clients, per the current MCP authorization spec.
ticket_type: feature
status: todo
blocked_by: [05]
branch: feat/agent-auth
timestamp: 2026-12-06T10:36:31+09:00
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

- [ ] Tests: wrong/expired/revoked token refused; read token cannot write; PKCE and redirect URI checks; refresh rotation
- [ ] Claude (custom connector) and MCP Inspector complete the OAuth flow against `wrangler dev` or a preview URL
- [ ] Tokens never appear in logs or analytics
- [ ] `cargo` checks green

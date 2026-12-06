---
type: Reference
title: "bookmarks-worker — auth"
description: Owner sign-in (magic link, Google, password fallback), sessions and CSRF, personal access tokens, the who-am-I route and the OAuth 2.1 server for MCP clients.
timestamp: 2026-12-06T15:11:58+09:00
---

# bookmarks-worker — auth

Part of [the worker README](../README.md).

## Owner auth (ticket 05)

Sign-in methods, all for the one owner:

- **Magic link** (`/login`): the email form answers every address the
  same way (303 to `/login?sent=1`); only `OWNER_EMAIL` gets a link. The
  link token is 32 random bytes, stored as SHA-256, single use, 15
  minutes. The email goes out over `POST https://api.zeptomail.com/v1.1/email`
  from `noreply@mobayilo.com`, sent in `waitUntil` so the reply takes the
  same time for every address. Opening the link shows a confirm button; a
  `GET` never signs in, so mail scanners cannot use the link up.
- **Google** when `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` are set:
  authorization code flow with PKCE S256, `state` (single use, 10 min,
  bound to the browser by a cookie) and `nonce`. The ID token comes straight
  from Google's token endpoint over TLS; `iss`, `aud`, `exp`, `nonce`,
  `email_verified` and `email == OWNER_EMAIL` are checked.
- **`ADMIN_PASSWORD`** only while `ZEPTOMAIL_SEND_MAIL_TOKEN` is unset
  (recovery, see `docs/RUNBOOK.md`); compared in constant time.

A sign-in makes a session: 32 random bytes in the cookie
`bookmarks_session` (`HttpOnly; Secure; SameSite=Lax; Path=/`, 14 days),
SHA-256 in D1 (`migrations/0003_auth.sql`). `POST /logout` revokes the row.
The sign-in forms carry a double-submit CSRF token (cookie
`bookmarks_login_csrf`, `Path=/login`, `SameSite=Strict`). Sign-in `POST`s,
the Google routes and magic-link use count against `AUTH_RATE_LIMITER`.

### Contract for pages (tickets 03 and 04)

```rust
// None → not signed in: answer auth::login_redirect(req)
// (303 to /login?next=<path and query>).
let Some(session) = auth::page_owner(host, req).await else {
    return auth::login_redirect(req);
};
let csrf = session.csrf_token(); // String, stable for the session
```

- Put `csrf` in `<meta name="csrf-token" content="…">`. Scripts send it as
  the header `X-CSRF-Token` on `/api/v1` writes.
- HTML forms send it as the hidden field `csrf_token`; a page that takes
  its own form `POST` checks it with `session.verify_csrf(&field)`.
- Sign-out is a form `POST /logout` with the hidden field `csrf_token`.

`OwnerAuth::from_request` (write tools) accepts a bearer token (personal
access token or OAuth access token, no CSRF) or the session cookie; with
the cookie, `POST`, `PUT`, `PATCH` and `DELETE` need `X-CSRF-Token`, else
403 `csrf_invalid`.

## Agent auth (ticket 06)

### Personal access tokens

Made on `/admin/tokens` ("Agent access", signed-in owner only, every form
with the session's CSRF token; a token can never make or revoke tokens):
name, scope `read` or `write` (write implies read), expiry 30/90/365 days or
never. The token (`bkm_` + 43 characters) is shown once; D1 keeps its
SHA-256, a 4-character hint, the last use (to the minute) and the revoke
time. The same page lists the connected OAuth apps and revokes one or all.

```sh
T="Authorization: Bearer bkm_…"
curl -X POST "$B/api/v1/bookmarks" -H "$T" -H 'content-type: application/json' \
  -d '{"url":"https://example.com/"}'        # write token: 201
# a read token gets 403 insufficient_scope; a wrong, expired or revoked one 401 invalid_token
```

### Who am I: `GET /api/v1/token`

Auth introspection for the CLI (`bookmarks status`, `bookmarks login`) and
scripts. Not a registry tool (it describes the credential, not bookmarks),
so it is not in MCP or UTCP; OpenAPI lists it from
`bookmarks_tools::EXTRA_ROUTES` (`operationId` `get_token_info`), the
allow-list the drift tests accept besides the tools. Code: `auth::introspect`.

```sh
curl -s "$B/api/v1/token" -H "$T"
# {"success":true,"data":{"kind":"personal","scope":"write","name":"laptop","expires_at":"2027-03-06T01:02:03.456Z"}}
```

| `kind` | Credential | Fields |
|---|---|---|
| `personal` | a personal access token | `scope`, `name`, `expires_at` (absent: never) |
| `oauth` | an OAuth access token for `<origin>/api/v1` | `scope`, `name` (the client), `expires_at` (1 h), `resource` |
| `session` | the owner's session cookie | `scope` (`write`), `expires_at` |

It never returns the token or its hash; `cache-control: no-store`, no
CORS header. No, a wrong, expired or revoked credential, a refresh token
or a token for `/mcp`: 401 with `WWW-Authenticate: Bearer
resource_metadata="<origin>/.well-known/oauth-protected-resource/api/v1"`
(plus `error="invalid_token"` when one was sent). Other methods: 405.
Counts against `API_RATE_LIMITER`. Tests: `tests/token_info.rs`.

### OAuth 2.1 for MCP clients

The Worker is the authorization server and the resource server.

| Endpoint | What |
|---|---|
| `GET /.well-known/oauth-protected-resource` and `…/mcp` | RFC 9728, resource `<origin>/mcp` |
| `GET /.well-known/oauth-protected-resource/api/v1` | RFC 9728, resource `<origin>/api/v1` |
| `GET /.well-known/oauth-authorization-server` | RFC 8414 (issuer = origin) |
| `POST /oauth/register` | RFC 7591 registration (JSON) |
| `GET /oauth/authorize` | consent page (sign-in first, then back) |
| `POST /oauth/authorize` | the consent form: Allow / Allow read only / Deny |
| `POST /oauth/token` | `authorization_code` (PKCE S256) and `refresh_token` |
| `POST /oauth/revoke` | RFC 7009; ends the whole grant |

- Clients: a Client ID Metadata Document (`client_id` is its `https` URL;
  fetched, checked and cached 10 minutes) or a registered client
  (`bkmc_…`; `token_endpoint_auth_method` `none`, `client_secret_basic` or
  `client_secret_post`).
- Codes: 10 minutes, single use (a second use revokes the grant). Access
  tokens `bkma_…`: 1 hour, bound to one resource. Refresh tokens `bkmr_…`:
  30 days, rotated on every use; presenting a rotated one revokes the grant.
- A 401 from `/api/v1` (or `/mcp`) carries `WWW-Authenticate: Bearer
  resource_metadata="<origin>/.well-known/oauth-protected-resource/<path>"`
  (plus `error="invalid_token"` when a token was refused); a read-only
  token on a write tool gets 403 with `error="insufficient_scope",
  scope="read write"`.

Drive it with curl against `wrangler dev` (sign in first and keep the
cookie jar; `V` is a PKCE verifier, `C` its S256 challenge):

```sh
curl -X POST $B/oauth/register -H 'content-type: application/json' \
  -d '{"client_name":"curl","redirect_uris":["http://127.0.0.1:9999/cb"],"token_endpoint_auth_method":"none"}'
# open $B/oauth/authorize?response_type=code&client_id=$CID&redirect_uri=…&code_challenge=$C&code_challenge_method=S256&state=x&resource=$B/mcp
# press Allow; the browser goes to http://127.0.0.1:9999/cb?code=…&state=x&iss=…
curl -X POST $B/oauth/token -d grant_type=authorization_code -d client_id=$CID \
  -d code=$CODE -d code_verifier=$V -d redirect_uri=http://127.0.0.1:9999/cb
curl -X POST $B/oauth/token -d grant_type=refresh_token -d client_id=$CID -d refresh_token=$RT
```

### Spec notes

Followed: the MCP authorization specification, revision **2026-07-28**
(modelcontextprotocol.io/specification/2026-07-28/basic/authorization), with
OAuth 2.1 (draft-ietf-oauth-v2-1-13), RFC 9728, RFC 8414, RFC 8707,
RFC 7591, RFC 7009, RFC 7636, RFC 9207 and
draft-ietf-oauth-client-id-metadata-document-00.

- That revision makes CIMD the preferred registration (`SHOULD`) and
  deprecates DCR (kept for at least 12 months). Both are offered;
  `client_id_metadata_document_supported: true` is advertised.
- `code_challenge_methods_supported: ["S256"]` must be present or clients
  refuse to go on; `plain` is refused.
- `iss` is sent on every authorization response and
  `authorization_response_iss_parameter_supported: true` is advertised.
- Clients send `resource` (RFC 8707) in both requests; the server checks it
  is one of its two resources and that tokens are used only there.
- Public clients must get rotating refresh tokens; the server rotates for
  every client.
- Consent pages must show the redirect host and warn about `localhost`.
- `cloudflare/workers-oauth-provider` (JS) was read for patterns, not used:
  hashed tokens, grants as the unit of revocation, resource-bound tokens,
  open CORS on the machine endpoints, and the `global_fetch_strictly_public`
  flag for CIMD. One difference: it accepts the previous refresh token once
  more (network retries); this server treats any reuse as theft, as OAuth
  2.1 §4.14.2 suggests for public clients.

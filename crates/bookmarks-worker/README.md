# bookmarks-worker

The Cloudflare Worker of Bookmarks (ticket 02 of
[the migration map](../../docs/rust-agent/map.md)): `workers-rs` on D1.

- `/api/v1`: the REST view of the tool registry
  ([`bookmarks-tools`](../bookmarks-tools/README.md)), with the envelope
  `{ "success": true, "data": … }` / `{ "success": false, "error": { "code", "message" } }`,
  and `GET /api/v1/openapi.json` (OpenAPI 3.1).
- The legacy API with byte-identical JSON: `GET /api/resources`,
  `/api/categories`, `/api/weather`, `/api/location`. The old write routes
  answer `410 Gone` with a pointer to `/api/v1`.
- Enrichment on save, the OKF export zip, owner auth for writes, and a
  rate limit on both APIs.
- Owner sign-in (ticket 05): `/login` (magic link over ZeptoMail, Google,
  `ADMIN_PASSWORD` fallback), D1 sessions, CSRF, `/logout`. See
  [Owner auth](#owner-auth-ticket-05).

- Agent auth (ticket 06): personal access tokens and an OAuth 2.1
  authorization server for MCP clients, `/admin/tokens`. See
  [Agent auth](#agent-auth-ticket-06).

- HTML pages (ticket 03): the board `/` and the admin `/admin`, askama
  templates with the old Next.js markup, plus the browser assets from
  [`web/`](../../web) on Workers Static Assets. See
  [Pages and assets](#pages-and-assets-ticket-03).
- Agent surface (ticket 07): `/mcp` (MCP, Streamable HTTP), `/utcp`
  (UTCP manual), `/.well-known/agent-card.json` (A2A) and `/llms.txt`,
  all generated from the registry. See [Agent surface](#agent-surface-ticket-07).
- Capture (ticket 04): `/capture` (the bookmarklet and the iOS Shortcut
  steps) and `/save` (the bookmarklet's window). See
  [Capture](#capture-ticket-04).
- Distribution and metrics (ticket 09): `/agents` ("Use with your AI",
  public, tool list from the registry), one Analytics Engine data point per
  API call (`usage/`, binding `BOOKMARKS_USAGE`, no-op without it; fields
  and queries in `docs/RUNBOOK.md`, "Usage metrics"), `server.json` (repo
  root, checked by `tests/registry.rs`) and the registry proof route.
  Tests: `tests/usage.rs`, `tests/agents_page.rs`, `tests/registry.rs`.

The Worker config is [`wrangler.jsonc`](../../wrangler.jsonc) at the repo
root; CI, deploy, the cutover and the data move are in
[`docs/RUNBOOK.md`](../../docs/RUNBOOK.md) (ticket 08).

## Layout

| Module | Job |
|---|---|
| `router` | `/api/v1` → `api`, legacy paths → rate limit → `legacy`, `/login*` and `/logout` → `auth`, `/.well-known/oauth-*` and `/oauth/*` → `auth::oauth`, `/admin/tokens*` → `auth::admin`, `/mcp` → `mcp`, `/utcp` + agent card + `/llms.txt` → `agents`, `/.well-known/mcp-registry-auth` → `registry`, `/`, `/admin`, `/capture`, `/save` and `/agents` → `pages`, else 404; every request goes through `usage::Meter` |
| `mcp/` | the MCP server: transport, Origin check, CORS, rate limit, auth (`mod.rs`), era and header rules (`era.rs`), methods (`methods.rs`), JSON-RPC errors (`rpc.rs`) |
| `agents` | serves the UTCP manual, the A2A card and `llms.txt` (built by `bookmarks_tools::agents`) |
| `api` | registry dispatch: CORS, rate limit, owner auth, body cap, envelope, 201/405/zip; `/api/v1/token` goes to `auth::introspect` |
| `auth/` | `OwnerAuth` (the only write gate), sessions, CSRF, the sign-in routes, ZeptoMail, Google; `pat` (personal tokens), `oauth/` (the OAuth server), `admin` (`/admin/tokens`) |
| `pages/` | the HTML pages: `board` (`/`), `admin` (`/admin`, behind `auth::page_owner`), `capture` (`/capture`, the bookmarklet), `save` + `save_form` (`/save`), `agents` (`/agents`, ticket 09), `format` (dates, short URLs), `theme` (the pre-paint script) |
| `backend/` | the `Backend` trait of the registry over `store/` and `enrich/` |
| `store/` | the SQL (D1 dialect, `?1` parameters) |
| `enrich/` | page/Supadata/YouTube metadata and the AI category pick |
| `legacy/` | the old routes, with JS `Number()`, `encodeURIComponent` and ICU-like sort |
| `okf`, `zip` | the OKF bundle (same files as the retired `pnpm okf:export`) and a stored zip |
| `usage/` | usage metrics (ticket 09): which surface and tool a request is (`classify`), the data point, `Meter` around every request in `router` |
| `registry` | `/.well-known/mcp-registry-auth`, the MCP Registry's HTTP domain proof from `MCP_REGISTRY_AUTH` (404 when unset) |
| `host`, `http` | the platform seam: plain request/response values and the `Host` trait |
| `glue/` | wasm32 only: `#[event(fetch)]` and `Host` over D1, `fetch`, `waitUntil`, Cache API, rate limiters |

Everything except `glue/` is plain Rust, tested natively: `tests/common`
implements `Host` over SQLite (`rusqlite`) running the same migrations and
SQL, with canned upstream answers.

## Pages and assets (ticket 03)

- `templates/base.html`: the head (fonts preload, `/assets/app.css`, the
  inline theme script from `pages::theme`, `/assets/app.js`). Every page
  extends it: `board.html` (+ `footer.html`), `admin.html`, and the auth
  pages `login.html`, `tokens.html`, `consent.html`.
- The board works without JavaScript: filters are submit buttons of a GET
  form (`/?category=<slug>`, `/?more=1`). With JavaScript they filter in
  place (`hidden`) like the old React page.
- `/admin` needs the owner's session (`auth::page_owner`, else `303
  /login?next=%2Fadmin`); it renders the session's CSRF token in
  `<meta name="csrf-token">`; the admin script sends it as `X-CSRF-Token`
  with the cookie to `/api/v1`. Sign-out is a form `POST /logout`.
- Assets: `pnpm web:build` (Vite 8, `web/vite.config.ts`) writes
  `web/dist/assets/app.{js,css}` (fixed names), `web/dist/fonts/*` and
  `favicon.ico`. The root `wrangler.jsonc` `assets.directory` serves them before
  the Worker runs; the wrangler `build` command runs the web build first.
- Screenshots and the pixel diff against the old app:
  [`docs/rust-agent/screenshots/DIFF.md`](../../docs/rust-agent/screenshots/DIFF.md)
  (`pnpm screenshots <base-url> <out-dir> worker`, `pnpm screenshots:diff`;
  lossless WebP, needs `cwebp`/`dwebp`).
- `/admin/tokens` (ticket 06) uses the admin's look; below 900 px its token
  and app tables become stacked cards (`data-label` on each cell). The
  admin's links table does the same since ticket 04.

## Capture (ticket 04)

Telegram capture is gone (map D8). The owner saves links two ways:

- **Bookmarklet** (desktop). `/capture` (owner session) shows it as a
  draggable `javascript:` link, built in `pages::capture::bookmarklet` for
  the request's origin. It reads `location.href`, `document.title` and the
  meta description (or `og:description`), collapses white space, cuts title
  and description to the core limits (500 / 1000 UTF-16 units) and opens
  `<origin>/save?url=&title=&description=` in a 560 × 720 window named
  `bookmarks-save`. It adds no element and loads no script into the page,
  so a strict CSP on the page does not stop it.
- **iOS Shortcut**. `/capture` gives step-by-step build instructions
  (Share Sheet → Get URLs → Get Contents of URL `POST <origin>/api/v1/bookmarks`
  with `Authorization: Bearer bkm_…` and JSON `{url}` → notification), a
  button to `/admin/tokens` for a `write` token, and a curl test. A
  ready-made iCloud link can only be made on an iPhone:
  `pages::capture::ICLOUD_SHORTCUT_URL` is the marked place for it.

`/save`:

| Request | Answer |
|---|---|
| `GET /save?url=&title=&description=`, no session | `303 /login?next=<path and query>`; sign-in comes back with the query |
| `GET` (owner) | the prefilled form; a new URL with a title gets the AI-suggested category (or `other` with the reason); a known URL shows "Already saved on <day> in <category>", its stored values and **Update**. Never writes. |
| `POST` (owner) | fields `csrf_token`, `url`, `title`, `description`, `category` (empty = pick for me) → the `save_bookmark` tool (upsert by URL) → "Saved"/"Updated"; the script closes the window after 1.2 s (the page says so when the browser refuses) |
| `POST` with `Sec-Fetch-Site` other than `same-origin`, or an `Origin` other than this site (`null` too) | `403`, before the session is read |
| `POST` without the session's CSRF token | `403`, the form again with "The form expired" |

Both pages are `no-store`, `X-Frame-Options: DENY` and `Referrer-Policy:
same-origin` (`no-referrer` would make browsers send `Origin: null` on the
page's own POST). Tests: `tests/capture.rs`. Browser check of the
bookmarklet on a strict-CSP page in Chromium, Firefox and WebKit:
`pnpm bookmarklet:check <base-url>` (needs `ADMIN_PASSWORD`, see
`scripts/screenshots/bookmarklet-check.ts`). Screenshots:
`pnpm screenshots:capture <base-url> <out-dir>`.

## Run locally

From the repo root (wrangler is pinned in `package.json`):

```sh
cp .dev.vars.example .dev.vars     # gitignored; set OWNER_EMAIL, ADMIN_PASSWORD (12+ characters)
pnpm exec wrangler d1 migrations apply bookmarks --local
pnpm exec wrangler dev             # pnpm web:build + worker-build, serves :8787
```

Optional: load the fixture data (or a real export) with the importer:
`cargo run -p bookmarks-pg-to-d1 -- fixtures/pg/dump.sql --out /tmp/import.sql`
then `pnpm exec wrangler d1 execute bookmarks --local --file /tmp/import.sql`.

| Setting | Kind | Meaning |
|---|---|---|
| `DB` | D1 binding | the database (`migrations/` at the repo root) |
| `API_RATE_LIMITER` | Rate Limiting binding | 60 calls / 60 s per client IP: `/api/v1`, legacy, `/mcp` (every POST) and the discovery documents |
| `MCP_ALLOWED_ORIGINS` | var | optional, comma-separated: more browser origins allowed to call `/mcp` (own origin and `localhost` always are) |
| `AUTH_RATE_LIMITER` | Rate Limiting binding | 5 sign-in attempts / 60 s per client IP |
| `OWNER_EMAIL` | secret | the owner's address: the only one that gets a magic link or passes Google |
| `ZEPTOMAIL_SEND_MAIL_TOKEN` | secret | ZeptoMail "Send Mail" token; unset → the magic link is written to the Worker log, and `ADMIN_PASSWORD` is allowed |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | secret | both set → "Continue with Google"; redirect URI `<origin>/login/google/callback` |
| `ADMIN_PASSWORD` | secret | fallback sign-in, only while no email provider is set; 12+ characters |
| `ANTHROPIC_API_KEY`, `OPENAI_API_KEY` | secret | AI category pick; none → `other` |
| `AI_PROVIDER` | var | `anthropic`, `openai` or `none`; empty → the first key present |
| `AI_MODEL` / `CLAUDE_MODEL` | var | model override; default `claude-haiku-5-5` / `gpt-4.1-mini` |
| `SUPADATA_API_KEY` | secret | metadata API for YouTube and social links |
| `WEATHER_LAT`, `WEATHER_LON` | var | default location of `/api/weather` |

## `/api/v1` with curl

Sign in at `/login`, open `/admin/tokens`, create a personal access token
(scope `write`) and copy it (it is shown once).

```sh
B=http://localhost:8787
T="Authorization: Bearer bkm_…"   # your personal access token

curl "$B/api/v1/openapi.json"
curl "$B/api/v1/bookmarks?category=technology&limit=20&offset=0"   # list_bookmarks
curl "$B/api/v1/search?q=東京&limit=10"                            # search_bookmarks
curl "$B/api/v1/bookmarks/42"                                       # get_bookmark (id)
curl "$B/api/v1/bookmarks/rust-the-book-f4441b1"                    # get_bookmark (slug)
curl "$B/api/v1/categories"                                         # list_categories
curl -o bookmarks-okf.zip "$B/api/v1/export/okf"                    # export_okf

curl -X POST "$B/api/v1/bookmarks" -H "$T" -H 'content-type: application/json' \
  -d '{"url":"https://example.com/"}'                               # save_bookmark (201)
curl -X PATCH "$B/api/v1/bookmarks/42" -H "$T" -H 'content-type: application/json' \
  -d '{"title":"New title","categorySlug":"tools"}'                 # update_bookmark
curl -X DELETE "$B/api/v1/bookmarks/42" -H "$T"                     # delete_bookmark
curl -X POST "$B/api/v1/categories" -H "$T" -H 'content-type: application/json' \
  -d '{"name":"Music","slug":"music"}'                              # create_category
curl -X PATCH "$B/api/v1/categories/15" -H "$T" -H 'content-type: application/json' \
  -d '{"name":"Music & Sound","slug":"music"}'                      # update_category
```

The sign-in routes have tests in `tests/auth_login.rs`,
`tests/auth_session.rs` and `tests/auth_google.rs`. Each API route has tests in `tests/api.rs`, `tests/token_info.rs`, `tests/categories.rs`,
`tests/save.rs` and `tests/okf.rs`; the legacy routes in `tests/legacy.rs`;
agent auth in `tests/agent_pat.rs`, `tests/agent_oauth.rs`,
`tests/agent_oauth_checks.rs` and `tests/agent_cimd.rs`; the agent surface
in `tests/mcp_protocol.rs`, `tests/mcp_auth.rs` and `tests/agent_drift.rs`.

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

## Decisions

- **Search**: `title_fold`/`description_fold` columns (NFKC + Unicode lower
  case) and `instr()`, not `LIKE`+`lower()` (ASCII-only in SQLite) and not
  FTS5 (no 1–2 kanji queries, no `d1 export`). See the
  [bookmarks-core README](../bookmarks-core/README.md#search-decision-for-d1-ticket-02).
- **`created_at`**: one canonical text form, `YYYY-MM-DDTHH:MM:SS.ffffffZ`.
  Exact for every Postgres value, and text order is time order. `/api/v1`
  returns it as stored; the legacy routes and the OKF export use JS
  `toISOString()` (milliseconds, cut), as before.
- **Ids**: `INTEGER PRIMARY KEY AUTOINCREMENT`, so imported ids stay and a
  deleted id is not reused (the importer also carries the sequence).
- **Category order**: by name in code-point order, the same as the
  production `postgres:16-alpine` (musl) database.
- **Legacy routes**: same bytes as the Next.js routes for the same rows and
  upstream answers (31 recorded cases). Two intended differences: garbage
  `limit`/`offset` is a 400 (Next.js gave a 500), and the countries list is
  cached in the Cache API instead of Next's data cache.
- **CORS**: `Access-Control-Allow-Origin: *` only on public reads (and their
  errors and preflights) and `openapi.json`. Writes have no CORS header, so a
  page on another origin cannot call them with a browser; the preflight
  allows only `GET`.
- **Writes**: `OwnerAuth` looks the bearer token up by its SHA-256 (a
  personal access token, or an OAuth access token for this resource) and
  needs the `write` scope, or takes a live session with its CSRF token. Bodies over 64 KiB are 413.
- **CSRF token**: SHA-256 of a fixed prefix and the session id. It needs no
  storage, stays the same for the session, and differs from the stored
  session hash.
- **Enrichment budget**: each metadata request has a 10 s timeout; the page
  body is read as a stream and cut at 512 KiB (`MAX_HTML_BYTES`), the
  parse only reads the `<head>`. A cut page gives the note "The page is
  larger than 512 KiB; only its first 512 KiB were read for metadata." in
  `enrichment.notes`. The AI call has a 20 s timeout and a 256 KiB reply cap.
  Every failure (timeout, DNS, HTTP error, bad AI reply) falls back to the
  domain as title or `other` as category, with a note, and the bookmark is saved.
- **AI model**: `claude-haiku-5-5` (current Haiku), `max_tokens` 256,
  thinking disabled (a one-word classification). OpenAI stays `gpt-4.1-mini`.
- **Legacy rows that break today's rules** (for example a `mailto:` URL)
  can be read and deleted, not edited. The importer report lists them.

## Measurements (2026-12-06, wrangler 4.171, local D1, Apple silicon)

Worker size (`worker-build --release`, `opt-level = 3`, LTO, `wasm-opt`):
`index_bg.wasm` 2,053,303 bytes, **777 KB gzip**, plus `index.js` 28 KB.
After ticket 06: 2,262,483 bytes, 856 KB gzip. After ticket 07: 2,334,648 bytes, 884 KB gzip.
The free plan limit is 3 MB compressed.

`wrangler dev` has no CPU-time counter, so these are the **wall times** of
the request span in the local trace store (40 requests each, 10 bookmarks).
For routes without outbound requests, wall time is an upper bound of CPU
time (it also contains the local D1 calls).

| Request | avg | max |
|---|---|---|
| `GET /api/v1/bookmarks?limit=50` (list) | 1.3 ms | 3 ms |
| `GET /api/v1/search?q=café` | 1.4 ms | 2 ms |
| `POST /api/v1/bookmarks` with title + category (save, no fetch) | 1.5 ms | 2 ms |

A save that fetches the page is network-bound (1–2.6 s for Wikipedia pages
cut at 512 KiB). The parse itself takes 74 µs natively for 512 KiB of
Wikipedia HTML (it stops at `</head>`), so its CPU share stays far below
the 10 ms free-plan limit. Check real CPU time in Workers Observability
after the first deploy (ticket 08).

## Checks

```sh
pnpm web:build && pnpm typecheck && pnpm lint
cargo test -p bookmarks-worker
cargo clippy -p bookmarks-worker --all-targets -- -D warnings
cargo clippy -p bookmarks-worker --target wasm32-unknown-unknown -- -D warnings
pnpm exec wrangler deploy --dry-run --env= --outdir /tmp/bookmarks-worker   # web build + worker-build --release
```

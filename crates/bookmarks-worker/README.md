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

HTML pages come with ticket 03; personal access tokens and MCP OAuth with
ticket 06; the domain and the data move with ticket 08.

## Layout

| Module | Job |
|---|---|
| `router` | `/api/v1` → `api`, legacy paths → rate limit → `legacy`, `/login*` and `/logout` → `auth`, else 404 |
| `api` | registry dispatch: CORS, rate limit, owner auth, body cap, envelope, 201/405/zip |
| `auth/` | `OwnerAuth` (the only write gate), sessions, CSRF, the sign-in routes, ZeptoMail, Google |
| `backend/` | the `Backend` trait of the registry over `store/` and `enrich/` |
| `store/` | the SQL (D1 dialect, `?1` parameters) |
| `enrich/` | page/Supadata/YouTube metadata and the AI category pick |
| `legacy/` | the old routes, with JS `Number()`, `encodeURIComponent` and ICU-like sort |
| `okf`, `zip` | the OKF bundle (same files as `pnpm okf:export`) and a stored zip |
| `host`, `http` | the platform seam: plain request/response values and the `Host` trait |
| `glue/` | wasm32 only: `#[event(fetch)]` and `Host` over D1, `fetch`, `waitUntil`, Cache API, rate limiters |

Everything except `glue/` is plain Rust, tested natively: `tests/common`
implements `Host` over SQLite (`rusqlite`) running the same migrations and
SQL, with canned upstream answers.

## Run locally

```sh
cd crates/bookmarks-worker
printf 'DEV_OWNER_TOKEN=<16+ random characters>\nOWNER_EMAIL=you@example.com\n' > .dev.vars   # gitignored
npx wrangler@latest d1 migrations apply bookmarks --local
npx wrangler@latest dev            # builds with worker-build, serves :8787
```

Optional: load the fixture data (or a real export) with the importer:
`cargo run -p bookmarks-pg-to-d1 -- ../../fixtures/pg/dump.sql --out /tmp/import.sql`
then `npx wrangler@latest d1 execute bookmarks --local --file /tmp/import.sql`.

| Setting | Kind | Meaning |
|---|---|---|
| `DB` | D1 binding | the database (`migrations/` at the repo root) |
| `API_RATE_LIMITER` | Rate Limiting binding | 60 calls / 60 s per client IP, `/api/v1` and legacy |
| `AUTH_RATE_LIMITER` | Rate Limiting binding | 5 sign-in attempts / 60 s per client IP |
| `DEV_OWNER_TOKEN` | secret | Bearer token for write tools; unset or shorter than 16 → bearer writes are 401 (ticket 06 replaces it) |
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

```sh
B=http://localhost:8787
T="Authorization: Bearer $DEV_OWNER_TOKEN"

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
`tests/auth_session.rs` and `tests/auth_google.rs`. Each API route has tests in `tests/api.rs`, `tests/categories.rs`,
`tests/save.rs` and `tests/okf.rs`; the legacy routes in `tests/legacy.rs`.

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

`OwnerAuth::from_request` (write tools) accepts the `DEV_OWNER_TOKEN`
bearer (no CSRF) or the session cookie; with the cookie, `POST`, `PUT`,
`PATCH` and `DELETE` need `X-CSRF-Token`, else 403 `csrf_invalid`.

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
- **Writes**: `OwnerAuth` compares the bearer token in constant time, or
  takes a live session with its CSRF token. Bodies over 64 KiB are 413.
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
cargo test -p bookmarks-worker
cargo clippy -p bookmarks-worker --all-targets -- -D warnings
cargo clippy -p bookmarks-worker --target wasm32-unknown-unknown -- -D warnings
(cd crates/bookmarks-worker && worker-build --release)
```

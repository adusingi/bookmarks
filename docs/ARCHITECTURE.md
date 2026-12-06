# ARCHITECTURE — Bookmarks
*Last updated: 2026-12-06 (ticket 08: Cloudflare only; Docker, Postgres and Telegram removed)*

The plan and its decisions (D1–D8) are in [`rust-agent/map.md`](rust-agent/map.md).
Each crate's README has the detail; this file is the overview.

---

## 1. Project structure

```
bookmarks/
├── crates/
│   ├── bookmarks-core/      # pure Rust, no I/O (native + wasm32): URL rules, slugs, OKF
│   │                        # concept build/validate/render, metadata parse from HTML,
│   │                        # category-reply parse, search fold, timestamps, limits
│   ├── bookmarks-tools/     # the tool registry (D7): each tool once → REST, OpenAPI,
│   │                        # MCP tools/list, UTCP, A2A card, llms.txt (drift-tested)
│   └── bookmarks-worker/    # the Cloudflare Worker (workers-rs + D1)
│       ├── src/router.rs    # path → module
│       ├── src/api.rs       # /api/v1 (registry dispatch)
│       ├── src/legacy/      # GET /api/resources, /api/categories, /api/weather, /api/location
│       ├── src/auth/        # sign-in, sessions, CSRF, personal tokens, OAuth 2.1 server
│       ├── src/mcp/         # /mcp (Streamable HTTP, stateless)
│       ├── src/agents.rs    # /utcp, agent card, llms.txt
│       ├── src/pages/       # HTML pages (askama templates in templates/)
│       ├── src/backend/, store/, enrich/   # registry backend, D1 SQL, metadata + AI
│       └── src/glue/        # wasm32 only: the workers-rs entry and bindings
├── web/                     # browser assets: CSS + themes, a small strict-TS bundle (Vite)
├── migrations/              # D1 SQL migrations (schema, seed categories, auth tables)
├── scripts/
│   ├── pg-to-d1/            # one-time Postgres → D1 importer, checksums, dry run
│   ├── screenshots/         # Playwright screenshots + pixel diff (UI regressions)
│   ├── gen-fixtures.ts      # golden fixtures from the old TypeScript code
│   └── fixtures/
├── lib/okf/                 # the TypeScript OKF reference (source of the golden fixtures)
├── fixtures/                # golden JSON + the frozen Postgres fixture dump
├── docs/                    # PRD, PLANNING, RUNBOOK, TASKS, ADRs, rust-agent/ plan
├── .github/                 # ci.yml, deploy.yml, actions/setup (pinned toolchains)
├── wrangler.jsonc           # the Worker config (bindings, assets, build)
├── Cargo.toml               # the Rust workspace
└── package.json             # web build, lint, typecheck, wrangler (pinned)
```

---

## 2. System diagram

```mermaid
graph TD
    Reader["Reader (browser)"]
    Owner["Owner (browser: /admin, /save, bookmarklet)"]
    Phone["Owner (iOS Shortcut)"]
    Agent["AI agent (MCP / UTCP / REST)"]
    Worker["Bookmarks Worker\n(Rust, workers-rs)"]
    Assets["Workers Static Assets\n(web/dist)"]
    D1["D1: bookmarks"]
    Zepto["ZeptoMail HTTP API"]
    Google["Google OAuth"]
    Pages["The saved page\n(HTML head)"]
    Supadata["Supadata / YouTube oEmbed"]
    AI["Anthropic or OpenAI\n(optional)"]
    Meteo["Open-Meteo, Nominatim,\nCountriesNow"]

    Reader -->|GET /, /api/resources| Worker
    Reader -->|CSS, JS, fonts| Assets
    Owner -->|session cookie + CSRF| Worker
    Phone -->|POST /api/v1/bookmarks\nBearer bkm_…| Worker
    Agent -->|/mcp OAuth or token\n/utcp, /api/v1| Worker
    Worker --> D1
    Worker -->|magic link| Zepto
    Worker -->|sign-in| Google
    Worker -->|metadata on save| Pages
    Worker -->|social/video metadata| Supadata
    Worker -->|category pick| AI
    Worker -->|weather badge| Meteo
```

| Path | Auth | What |
|---|---|---|
| `/`, `/?category=` | none | the public board |
| `/admin`, `/admin/tokens` | owner session | edit bookmarks and categories; personal tokens and OAuth apps |
| `/save`, `/capture` | owner session + CSRF | the bookmarklet's save window and the capture setup page |
| `/login*`, `/logout` | rate limited | magic link, Google, password fallback |
| `/api/v1/*` | reads public; writes need a token or session + CSRF | REST view of the registry; `openapi.json` |
| `/mcp` | reads public; writes need a Bearer token (OAuth or PAT) | MCP Streamable HTTP |
| `/utcp`, `/.well-known/agent-card.json`, `/llms.txt` | none | agent descriptions of the same tools |
| `/.well-known/oauth-*`, `/oauth/*` | OAuth 2.1 | the authorization server for MCP clients |
| `/api/resources`, `/api/categories`, `/api/weather`, `/api/location` | none | the legacy GET API, same JSON as the old app (D6); old write routes answer 410 |

---

## 3. Core components

### 3.1 `bookmarks-core`
The rules every surface shares: URL normalisation (http/https only), the slug
`slugify(title)-sha256(url)[0..7]`, the OKF v0.1 concept and its Markdown render,
`<head>` metadata parsing, the AI category reply parser, search fold (NFKC + lower
case), canonical timestamps. Golden fixtures from the old TypeScript code prove
byte-identical output (`fixtures/`, `scripts/gen-fixtures.ts`).

### 3.2 `bookmarks-tools`
Ten tools (`list_bookmarks`, `search_bookmarks`, `get_bookmark`, `list_categories`,
`export_okf`, `save_bookmark`, `update_bookmark`, `delete_bookmark`,
`create_category`, `update_category`), each with a description, schemars input and
output schemas, a scope and a REST binding. REST, OpenAPI, MCP, UTCP, the A2A card,
`llms.txt` and the coming CLI are generated from this list; drift tests fail if
they disagree.

### 3.3 `bookmarks-worker`
One Worker for people and agents. Plain Rust behind a `Host` trait (tested natively
over SQLite running the same migrations); only `glue/` touches workers-rs. Saving
fetches the page head (10 s, 512 KiB cap), asks Supadata/YouTube for social links,
and asks the AI provider for a category; every failure falls back (domain as title,
`other` as category) and the bookmark is still saved.

### 3.4 `web/`
Server-rendered HTML (askama) with one CSS file (Tailwind 4 + the board styles and
themes) and a small vanilla TypeScript bundle for filters, the theme switcher, the
weather badge and the admin forms. Built by Vite into `web/dist`, served as static
assets before the Worker runs.

### 3.5 Capture (D8)
A desktop bookmarklet opens `/save?url=&title=&description=` in a small window; the
owner confirms; the save is a same-origin POST with a CSRF token (a GET never
writes). The iOS share-sheet Shortcut POSTs `/api/v1/bookmarks` with a personal
access token. Telegram capture is removed.

---

## 4. Data store: D1 (`bookmarks`)

| Table | What |
|---|---|
| `categories` | `id`, `name`, `slug`, `seeded`, `created_at` — 12 seeded on a new install |
| `resources` | the bookmarks: `id`, `url` (unique), `title`, `description`, `category_id`, `type`, `tags` (JSON array), `slug` (unique), `created_at`, `title_fold`, `description_fold` |
| `auth_tokens`, `sessions` | magic-link tokens and owner sessions (SHA-256 only) |
| `personal_tokens` | agent tokens: hash, hint, scope, expiry, last use, revoke time |
| `oauth_clients`, `oauth_grants`, `oauth_codes`, `oauth_tokens` | the OAuth 2.1 server |

- `created_at` is text in one form, `YYYY-MM-DDTHH:MM:SS.ffffffZ`: exact for every old
  Postgres value, and text order is time order.
- Ids are `INTEGER PRIMARY KEY AUTOINCREMENT`, so imported ids stay and deleted ids
  are not reused.
- Search uses the fold columns with `instr()` (Unicode-aware; SQLite `LIKE` folds only ASCII).
- Migrations only add (see RUNBOOK): they run before the new code, so a rollback stays safe.
- The preview Worker `bookmarks-preview` has its own database `bookmarks-preview`.

The old Postgres database (production until the cutover) moves once with
`scripts/pg-to-d1`: every id, url, slug, date, category and tag is kept, proven by
row counts and checksums on both sides.

---

## 5. External integrations

| Service | Use | Needed |
|---|---|---|
| ZeptoMail HTTP API | magic-link email from `noreply@mobayilo.com` | for email sign-in |
| Google OAuth | "Continue with Google" | no |
| Anthropic / OpenAI | category pick (`AI_PROVIDER`, `AI_MODEL`) | no (→ `other`) |
| Supadata, YouTube oEmbed | metadata for social and video links | no |
| Open-Meteo, Nominatim, CountriesNow | the weather badge and location picker | no key |

---

## 6. Deployment and infrastructure

- **Cloudflare only (D3).** Worker `bookmarks` + D1 `bookmarks` + two Rate Limiting
  bindings (`API_RATE_LIMITER` 60/min, `AUTH_RATE_LIMITER` 5/min). Domain
  bookmarks.mobayilo.com (custom domain); news.infiniwa.com answers 301 to the same
  path and query. Self-hosters deploy the same config to their own account.
- **CI** (`.github/workflows/ci.yml`): no merge-conflict markers, fmt, clippy (native + wasm32), tests, lint,
  typecheck, web build without warnings, `wrangler deploy --dry-run` (production and preview). Every action is
  pinned to a commit SHA; `contents: read`.
- **Deploy** (`deploy.yml`): `main` → D1 migrations + `wrangler deploy`;
  `development` → the separate preview Worker `bookmarks-preview` (`--env preview`:
  own D1, rate limiters and secrets; never production data).
- **Branches:** work on `feat/*`/`fix/*`/`chore/*` → `development` → `main`.
- **Operations:** [`RUNBOOK.md`](RUNBOOK.md) (cutover, rollback, recovery).

---

## 7. Security

- **One owner (D5).** Reads are public; every write passes `OwnerAuth`.
- **Humans:** magic link to `OWNER_EMAIL` (single use, 15 min, same reply for every
  address), Google (PKCE, state, nonce, verified owner email), `ADMIN_PASSWORD` only
  without an email provider. Sessions: random 32 bytes in an `HttpOnly; Secure;
  SameSite=Lax` cookie, SHA-256 in D1, 14 days. Cookie writes need `X-CSRF-Token`.
- **Agents:** personal access tokens (`bkm_…`, `read`/`write`, hashed) and OAuth 2.1
  for MCP (CIMD and dynamic registration, PKCE S256, single-use codes, rotating
  refresh tokens with reuse detection, audience-bound access tokens). Tokens are
  never put in pages or browser storage; only a new token is shown once to the owner.
- **Abuse:** rate limits on the APIs, `/mcp` and sign-in; 64 KiB body cap; `/mcp`
  checks `Origin`; outbound fetches reach only the public internet
  (`global_fetch_strictly_public`).
- **Secrets** live in Worker secrets, never in `wrangler.jsonc` or the repo.

---

## 8. Development and testing

See README "Develop" and RUNBOOK "Checks". Tests: `cargo test --workspace`
(core against golden fixtures; tools drift; the Worker's routes, auth, OAuth, MCP and
pages over SQLite; the importer round trip). UI changes: `pnpm screenshots` +
`pnpm screenshots:diff` against the stored screenshots.

---

## 9. Glossary

| Term | Meaning |
|---|---|
| **Bookmark** | One saved link (table `resources`, an OKF concept of type `Link`). |
| **Category** | A label with a slug, for example `ai-ml`; seeded ones exist on a new install. |
| **Owner** | The one person who can write on an install (`OWNER_EMAIL`). |
| **Personal access token** | A `bkm_…` bearer token for scripts, the Shortcut and agents. |
| **Tool registry** | `bookmarks-tools`: the single list every API surface is generated from. |
| **OKF** | Open Knowledge Format v0.1: Markdown with YAML frontmatter; the export format. |
| **Legacy API** | The old GET routes kept with the same JSON for existing readers. |

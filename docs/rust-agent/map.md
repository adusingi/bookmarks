---
type: Map
title: "Map: Bookmarks — Rust Worker + agent-ready"
description: Why and how curator-board becomes Bookmarks, one Rust Cloudflare Worker with D1 that people and AI agents can use, with decisions, architecture and ticket order.
tags: [rust, cloudflare-workers, d1, mcp, utcp, a2a, oauth, agents]
timestamp: 2026-12-06T15:48:08+09:00
---

# Map: Bookmarks — Rust Worker + agent-ready

## Status (2026-12-06)

- All local work is done and merged into `development`: tickets 00–07 are done; the local
  parts of 08 (CI, deploy, `preview` env, old stack removed, cutover/rollback runbook, data-move
  dry run), 09 (usage metrics, `server.json`, `/agents`, launch kit) and 10 (`bookmarks` CLI,
  `GET /api/v1/token`, release workflow, Homebrew template) are merged.
- What is left needs the owner (08, 09 and 10 stay `in-progress`):
  1. Cutover, [docs/runbook/cutover.md](/docs/runbook/cutover.md): D1 + secrets, production
     export and dry run, push `development` → `main`, final import, DNS + 301, soak.
  2. Checks: magic link in a real inbox (05); Claude custom connector over OAuth (06/07);
     iOS Shortcut on a real iPhone and its iCloud link (04).
  3. After the cutover: MCP Registry publish and analytics token (09), CLI release + Homebrew
     tap (10), launch posts.
- Cutover: steps 1–5 done on 2026-12-06. **Bookmarks is live at https://bookmarks.mobayilo.com**
  (Worker + D1, 21 bookmarks moved, checksums identical). Owner decision: no 301 from
  news.infiniwa.com (free all infiniwa.com resources). Left: step 6 (soak, then remove the Dokploy
  compose), the CI API token, and the owner checks below. See ticket 08 "Cutover progress".
- The old app on news.infiniwa.com (Dokploy) still serves reads, with its bot stopped, until step 6.

## GitHub issues

Tracking issue [#12](https://github.com/adusingi/bookmarks/issues/12). One issue per ticket,
with native sub-issue and blocked-by links: 00 → #1, 01 → #2, 02 → #3, 03 → #4, 04 → #5,
05 → #6, 06 → #7, 07 → #8, 08 → #9, 09 → #10, 10 → #11. Merges go to `development`, so the
CTO closes each issue by hand (with the merge hash) when its ticket is merged.

## Thesis

People save links while they read, and later they ask their agent:
"What did I save about D1 last month?" or "Save this page under Japan."
Today only a Telegram bot can write, and nothing can be called by an agent.
Bookmarks becomes one small Rust service that people use in the browser and agents
use through REST, UTCP and MCP, with the owner's data safe behind real auth.

## What exists today (discovery)

- **App:** Next.js 16 + React 19. Public board (`/`, category filter, search, themes,
  weather badge) and an admin (`/admin`: edit and delete links, add and edit categories).
- **Data:** Postgres (Drizzle). `categories(id, name, slug, seeded, created_at)` and
  `resources(id, url unique, title, description, category_id, type, tags[], slug unique, created_at)`.
  Every resource is a valid OKF v0.1 concept (`lib/okf/`, ADR 0004); slug =
  `slugify(title)-sha256(url)[0..7]`. `pnpm okf:export` writes an OKF bundle.
- **Capture:** Node Telegram bot (`agent/`, grammy). It scrapes OG metadata (Supadata and
  YouTube oEmbed for social links), asks an AI provider (Anthropic, OpenAI or none →
  `other`) for a category slug, and POSTs `/api/resources` with `x-api-key`.
- **Auth:** `ADMIN_PASSWORD` → HMAC session cookie for the admin; `BOARD_API_SECRET`
  (`x-api-key`) for machine writes. Reads are public (ADR 0003).
- **External APIs:** Open-Meteo (weather, geocoding), Nominatim, CountriesNow, Supadata,
  Anthropic, OpenAI.
- **Deploy:** Docker Compose (board + bot + Postgres) on Dokploy, news.infiniwa.com.

## Decisions (owner, 2026-12-06)

These replace the brief's defaults where they differ (changes are marked).

| # | Decision | Why |
|---|---|---|
| D1 | **One pure Rust core crate `bookmarks-core`**: URL rules, slug and OKF concept build/validate, OKF render, metadata parse from HTML, category-reply parse, input limits. serde + schemars types. No I/O; builds for wasm32. | One source of truth for the Worker, the CLI and the tests. |
| D2 | **Changed: no WASM in the browser and no React.** The Worker renders HTML in Rust (askama templates). A small vanilla TS bundle (Vite) does the interactive parts (filter, theme switcher, weather badge, admin forms). The CSS and themes stay; screenshots must match today's UI. | The UI has little logic; server HTML is simpler and faster than a SPA plus WASM. |
| D3 | **Changed: Cloudflare only.** One Rust Worker (workers-rs) + D1. Docker Compose, Postgres and the Node bot are removed. Self-hosters deploy to their own Cloudflare account. Domain **bookmarks.mobayilo.com**; **news.infiniwa.com → 301** to the same path. Human auth = magic link to `OWNER_EMAIL` (ZeptoMail HTTP API); Google OAuth when `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` are set; `ADMIN_PASSWORD` only as the fallback when no email provider is set. Never WorkOS. | Low maintenance, zero ops, reuse world-time's Worker patterns. |
| D4 | **REST (`/api/v1`) is the real interface.** OpenAPI, UTCP (`/utcp`), MCP (`/mcp`, Streamable HTTP, stateless, current revision + the older `initialize` handshake), the A2A agent card and `llms.txt` describe it. | Same as world-time. |
| D5 | **One owner per install. Read tools are public; write tools need owner auth.** Agents get personal access tokens (REST, UTCP, CLI; hashed in D1, scopes `read`/`write`, made and revoked in the admin) and OAuth 2.1 for MCP clients (the Worker is its own authorization server; follow the current MCP authorization spec). Human sessions and machine tokens stay separate. | Bookmarks are personal data; agents act for the owner. |
| D6 | **No data loss.** A one-time Postgres → D1 move keeps every `id`, `url`, `slug`, `created_at`, category and tag identical, proven by tests. Old public URLs and the old GET API (`/api/resources`, `/api/categories`) keep the same JSON. | Links and readers exist in the wild. |
| D7 | **One tool registry** generates the REST routes, OpenAPI, UTCP, MCP `tools/list`, the A2A skills, `llms.txt` and the CLI commands. A drift test proves they match. It exists from ticket 02. | The descriptions cannot drift apart. |
| D8 | **New: Telegram capture is removed.** First release: a desktop **bookmarklet** (opens `/save?url=&title=&description=` in a small window; the page sends the browser's own metadata; saving is a same-origin POST with CSRF protection, never a GET with side effects) and an **iOS share-sheet Apple Shortcut** (POST `/api/v1/bookmarks` with a personal token; setup page in the app). No Android share target, email-to-save or browser extension for now. | Copying a link into Telegram while reading is poor UX. |

Kept from today: AI categorisation stays provider-agnostic (Anthropic, OpenAI, none);
with no key the category is `other`. Enrichment failures never block a save.
`BOARD_API_SECRET` and `x-api-key` are retired; personal tokens replace them.

## Target architecture

```
Cargo workspace (repo root)
  crates/bookmarks-core    pure Rust: url + slug + OKF concept/render, metadata parse,
                          category-reply parse, limits (wasm32 + native)
  crates/bookmarks-tools   tool registry: each tool once (name, agent description,
                          schemars input/output, scope read|write); shared by Worker + CLI
  crates/bookmarks-worker  workers-rs Worker + D1:
                            HTML pages (askama): /, /admin, /login, /save, /agents
                            legacy GET /api/resources, /api/categories, /api/weather, /api/location
                            /api/v1/* (REST from the registry), /api/v1/openapi.json
                            /utcp, /mcp, /.well-known/agent-card.json, /llms.txt
                            /.well-known/oauth-*, /oauth/* (MCP OAuth), auth routes
  crates/bookmarks-cli     `bookmarks` CLI on bookmarks-tools (ticket 10)
web/                      vanilla TS + the current CSS, built by Vite into assets/
migrations/               D1 SQL migrations
fixtures/                 golden JSON from today's TS code
```

## Tools agents get (shape, finalised in ticket 02)

| Tool | Scope | What it does |
|---|---|---|
| `list_bookmarks` | public | Newest first; filter by category; limit/offset |
| `search_bookmarks` | public | Text search in title and description |
| `get_bookmark` | public | One bookmark by id or slug |
| `list_categories` | public | All categories with counts |
| `export_okf` | public | The whole board as an OKF v0.1 bundle |
| `save_bookmark` | write | url (+ optional title, description, category); enriches and categorises; upsert by url |
| `update_bookmark` | write | title, description, category |
| `delete_bookmark` | write | by id |
| `create_category` / `update_category` | write | name + slug |

## Order of work

```
00 rename ─┐
01 core ───┴─ 02 worker + D1 + registry + REST
                ├─ 03 UI ─────────────────────────────────┐
                └─ 05 human auth ─ 06 agent auth          │
                                     ├─ 04 capture ───────┤
                                     └─ 07 agent surface ─┴─ 08 CI + data move + cutover (owner)
                                                               ├─ 09 distribution + metrics
                                                               └─ 10 CLI
```

- 00 and 01 can run in parallel (01 does not touch names). 03 and 05 run in parallel after 02.
- 04 needs 05 (CSRF + session for `/save`) and 06 (tokens for the Shortcut).
- 07 needs 06 (write tools need tokens and MCP OAuth).
- **Nothing goes to `main` before ticket 08.** Production is unchanged until then.

## Ways of working

- The CTO session plans, reviews and merges. Workers (Opus 5.5, medium effort, worktree,
  background) do each ticket. Each brief: create the branch, `git reset --hard development`,
  check the expected commit.
- Gate before merge (CTO runs it): `cargo fmt --check`, `cargo clippy --all-targets -D warnings`
  (native + wasm32 for core), `cargo test`, the web build with no warnings, screenshots for UI.
- Merge `--no-ff` into `development`; then remove the worktree and its branch (standing owner
  approval in the brief). Never delete `main` or `development`.
- Files under 300 lines (hard limit 500). Local commits; no push without the owner.
- Outward steps (push, deploy, DNS, secrets, registry publish, posts) need the owner.

## Risks

- **CPU limit.** Parsing a large HTML page for metadata can exceed the free plan's 10 ms.
  Read at most a fixed number of bytes, stop at `</head>`, use a streaming parser
  (`lol_html`); measure in 02. If the owner's plan is paid, the limit is higher.
- **D1 vs Postgres.** `ILIKE` → SQLite `LIKE` is case-insensitive only for ASCII. Decide in 02:
  `LIKE` + `lower()` or FTS5. Postgres `created_at` has microseconds; store the exact text.
- **MCP OAuth is the hardest part.** The spec moves (protected resource metadata, client ID
  metadata documents, dynamic registration). Read the current spec in 06 and test with real
  clients (Claude, MCP Inspector).
- **Email deliverability.** Magic links depend on ZeptoMail; the `ADMIN_PASSWORD` fallback and
  a documented recovery path prevent a lockout.
- **Self-hosters lose Docker.** The README must give a short Cloudflare deploy path
  (`wrangler d1 create`, secrets, `wrangler deploy`) and a Postgres → D1 import for old installs.
- **Data move.** The production export from Dokploy is owner-assisted. Dry-run on a copy first;
  keep Dokploy running read-only until the soak period ends (ticket 08).

## Notes

- This map follows OKF v0.1: the map is `type: Map`; tickets are `type: Ticket` with
  `ticket_type`, `status` and `blocked_by` in frontmatter.
- Brief: [CTO brief](/docs/rust-agent-migration-prompt.md). Reference method:
  `~/Documents/Code/p/world-time/docs/rust-agent/`.

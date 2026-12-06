# PLANNING.md — Bookmarks
*Architecture, phases, and delivery direction*
*Last updated: 2026-12-06*

---

## Project Overview

**Bookmarks** is an open-source app for the links one person saves while reading.
It publishes them on a themed public board, and the owner's AI agents can search,
read and save them.

The active plan is the Rust migration in [`rust-agent/map.md`](rust-agent/map.md)
(decisions D1–D8, tickets 00–10). This file gives the direction; the map and its
tickets give the detail.

The current planning focus:

- finish the move from Next.js + Postgres + Telegram bot (Dokploy) to one Rust
  Cloudflare Worker + D1, without data loss (D3, D6)
- make Bookmarks usable by agents through REST, MCP and UTCP from one tool registry (D4, D7)
- keep human and agent auth separate and owner-only for writes (D5)
- capture without Telegram: bookmarklet and iOS Shortcut (D8)
- keep the public board and its themes exactly as they look today (D2)

---

## Architecture Overview

```text
Bookmarklet (/save)   iOS Shortcut          AI agents
 session + CSRF        Bearer token          MCP (OAuth) · UTCP · REST
        \                  |                     /
         ▼                 ▼                    ▼
   ┌─────────────── Bookmarks Worker (Rust, workers-rs) ───────────────┐
   │ pages (askama) · /api/v1 · legacy GET API · /mcp · /utcp · OAuth  │
   │ bookmarks-tools registry → bookmarks-core rules                    │
   │ enrichment: page head · Supadata · AI category (optional → other)  │
   └───────────────────────────────┬───────────────────────────────────┘
                                   ▼
                              D1 (bookmarks)
```

### Human vs machine auth

```text
Owner (browser) → magic link to OWNER_EMAIL / Google / ADMIN_PASSWORD fallback
                → session cookie (HttpOnly) + CSRF token → /admin, /save, writes

Scripts, Shortcut → personal access token (bkm_…, read|write, hashed)  → /api/v1, /utcp
MCP clients       → OAuth 2.1 (PKCE, audience-bound tokens)            → /mcp
```

---

## Technology Stack

| Layer | Choice | Rationale |
|---|---|---|
| **Runtime** | Cloudflare Workers, Rust (workers-rs → wasm32) | Zero ops, global, free plan fits a personal app |
| **Database** | Cloudflare D1 (SQLite) | Bound to the Worker; backups via export and Time Travel |
| **Core logic** | `bookmarks-core` (pure Rust, native + wasm32) | One source of truth for Worker, CLI and tests |
| **API description** | `bookmarks-tools` registry (schemars) | REST, OpenAPI, MCP, UTCP, A2A and `llms.txt` cannot drift |
| **HTML** | askama templates, server-rendered | Simple and fast; no SPA, no WASM in the browser |
| **Browser code** | vanilla TypeScript (strict) + Tailwind 4, Vite | Small bundle for filters, themes, weather, admin forms |
| **Email** | ZeptoMail HTTP API | The shared sender for mobayilo.com apps |
| **AI provider layer** | Anthropic, OpenAI or none | No hard dependency on one vendor |
| **CI/CD** | GitHub Actions (pinned SHAs) → `wrangler deploy` | Same method as world-time |

---

## Key Architectural Decisions

### Why Cloudflare only?
One Worker and one database replace three containers and a server. Self-hosters
deploy to their own account with `wrangler`. Docker, Postgres and the Node bot are gone.

### Why Rust and one tool registry?
Agents, people and the CLI must see the same tools with the same rules. The registry
generates every surface and drift tests prove they agree.

### Why separate human sessions from agent tokens?
A person signs in with email; an agent gets a scoped, revocable token. A leaked token
cannot sign in to the admin, and a session cannot be used from another site (CSRF).
`BOARD_API_SECRET` and `x-api-key` are retired.

### Why a bookmarklet and a Shortcut instead of Telegram?
Copying a link into a chat while reading is poor UX. The bookmarklet uses the page's
own title and description; the Shortcut is the share sheet on iOS.

### Why keep the legacy GET API?
Readers and links exist in the wild (D6). The old routes return the same JSON, and
news.infiniwa.com answers 301 to bookmarks.mobayilo.com with the same path.

### Why provider-agnostic AI categorization?
Operators choose their provider or run without one; without a key the category is `other`.

---

## Phases

### Done — migration tickets 00–03, 05–07
Rename to Bookmarks; core crate with golden fixtures; Worker + D1 + registry + REST;
askama UI matching the old screenshots; owner auth; personal tokens and OAuth; MCP,
UTCP, A2A card and `llms.txt`.

### Now — 04 capture and 08 CI + cutover
Bookmarklet, `/save`, iOS Shortcut; Telegram removed. CI and deploy workflows,
Docker/Postgres/Drizzle removed, then the owner-gated cutover (RUNBOOK "Cutover"):
production Postgres → D1 with checksums, DNS, 301, 14-day soak with rollback ready.

### Next — 09 distribution + metrics, 10 CLI
MCP Registry entry and usage metrics; the `bookmarks` CLI on the same registry.

---

## Risk Register

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Data loss in the Postgres → D1 move | Low | High | Importer keeps every value; row counts + checksums on both sides; Dokploy kept for 14 days |
| CPU limit on the free plan | Medium | Medium | Head-only parse, 512 KiB cap; watch CPU time in Observability after the cutover |
| Magic-link email fails | Low | High | Google sign-in; `ADMIN_PASSWORD` fallback; RUNBOOK recovery |
| MCP auth spec changes | Medium | Medium | Follow the current revision; keep the older handshake; test with real clients |
| Preview versions share the production D1 | Medium | Medium | Additive migrations only; previews are for checks, not test data |
| Docs drift from code | Medium | Medium | README, RUNBOOK, ARCHITECTURE and the crate READMEs change with the code |

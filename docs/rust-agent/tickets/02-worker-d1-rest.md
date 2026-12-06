---
type: Ticket
title: "02 — Rust Worker + D1 + tool registry + REST"
description: A workers-rs Worker on D1 with the tool registry, /api/v1 + OpenAPI, the legacy GET API with identical JSON, server-side enrichment and the Postgres → D1 importer.
ticket_type: feature
status: todo
blocked_by: [01]
branch: feat/bookmarks-worker
timestamp: 2026-12-06T10:41:44+09:00
---

# 02 — Rust Worker + D1 + tool registry + REST

Part of [the map](/docs/rust-agent/map.md).

## Scope

- Crates `crates/bookmarks-tools` (registry: name, agent-facing description, schemars
  input/output, scope `public`|`write`, handler trait; no Worker types) and
  `crates/bookmarks-worker` (workers-rs, `worker-build`, its own `wrangler.jsonc`).
  Read current Cloudflare docs (workers-rs, D1, rate limiting, static assets) first.
- **D1 schema** in `migrations/`: same tables and constraints as Postgres. `id INTEGER PRIMARY KEY`
  (explicit ids on import), `tags` as JSON text, `created_at` as the exact RFC 3339 text
  from Postgres (microseconds kept). Seed the 12 categories (`db/seed.ts`).
- **Search:** decide `LIKE` + `lower()` vs FTS5 (non-ASCII titles exist); write the decision
  and test it with Japanese and accented titles.
- **REST `/api/v1`** dispatched through the registry, envelope
  `{ success, data }` / `{ success, error: { code, message } }`: the tools in the map, plus
  `GET /api/v1/openapi.json` (OpenAPI 3.1). CORS open for public reads.
- **Write auth seam:** one `OwnerAuth` extractor. In this ticket it accepts only a dev token
  from a local secret (`DEV_OWNER_TOKEN`, refused when unset); tickets 05/06 replace it.
- **Legacy routes, same JSON as today** (D6): `GET /api/resources?category=&q=&limit=&offset=`,
  `GET /api/categories`, `GET /api/weather`, `GET /api/location` (Open-Meteo, Nominatim,
  CountriesNow proxied with the same timeouts). Old write routes return 410 with a pointer to `/api/v1`.
- **Enrichment on save** (moved from the bot): if the caller sends no title, fetch the page
  (byte cap, timeout), parse with `bookmarks-core`; Supadata / YouTube oEmbed for social URLs;
  AI category pick (Anthropic, OpenAI, none → `other`, keys as Worker secrets; check the
  current default Haiku model id). Any enrichment failure falls back and still saves.
- **OKF export**: `GET /api/v1/export/okf` returns a zip with the same files as `pnpm okf:export`.
- **Importer** `scripts/pg-to-d1/`: reads a `pg_dump --data-only` or a JSON export and writes
  D1 SQL. A test round-trips a fixture dump and proves ids, urls, slugs, tags, categories and
  `created_at` are identical. Rows that fail the newer core rules (for example a non-http(s)
  URL, see the `bookmarks-core` README differences) are imported as they are and listed in an
  import report; the importer never drops or rewrites a row (D6).
- Rate limit (Workers Rate Limiting binding) on `/api/v1` and the legacy API; a byte/CPU
  budget for metadata parse with a helpful error.

## Done when

- [ ] `wrangler dev` + local D1: every `/api/v1` route has a test and a curl example in the crate README
- [ ] Legacy GET JSON matches today's app for the same data (snapshot test against fixtures from the Next.js API)
- [ ] Importer round-trip test green on a dump with non-ASCII titles and microsecond timestamps
- [ ] Save with no AI key → category `other`; save with an unreachable URL still saves
- [ ] CPU per save and per list measured on `wrangler dev`; Worker size measured
- [ ] `cargo` checks green; no file over 300 lines without a reason

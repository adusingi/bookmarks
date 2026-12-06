---
type: Ticket
title: "08 — CI, data move and cutover to bookmarks.mobayilo.com"
description: GitHub Actions with pinned SHAs, the production Postgres → D1 move, the domain cutover with a 301 from news.infiniwa.com, and a rollback plan.
ticket_type: chore
status: todo
blocked_by: [03, 04, 07]
branch: chore/ci-cutover
timestamp: 2026-12-06T10:36:31+09:00
---

# 08 — CI, data move and cutover to bookmarks.mobayilo.com

Part of [the map](/docs/rust-agent/map.md) (D3, D6).

## Local part

- `.github/workflows/ci.yml`: fmt, clippy (native + wasm32 core), `cargo test`, web build
  (fails on warnings), `wrangler deploy --dry-run`. `deploy.yml`: `main` → `wrangler deploy`
  + `wrangler d1 migrations apply`; `development` → preview version. Actions pinned to SHAs; actionlint clean.
- Root `wrangler.jsonc` = the Worker. Delete Docker Compose, Dockerfiles, Drizzle, Postgres
  code and the Next.js config. Update README (self-host on Cloudflare), ARCHITECTURE,
  PLANNING, PRD, RUNBOOK, TASKS, and AGENTS.md (replace the Docker Compose and
  `BOARD_API_SECRET` guardrails with the D3/D5 rules).
- RUNBOOK sections: "Cutover", "Rollback", "Postgres → D1 for self-hosters".

## Owner-gated steps (CTO asks before each)

1. Cloudflare API token as a repo secret; create D1 `bookmarks`; set Worker secrets.
2. Export production Postgres from Dokploy (`pg_dump --data-only`); dry-run the import into a
   preview D1 and compare row counts + a checksum of (id, url, slug, created_at).
3. Push `development` → `main`; first deploy; check on the workers.dev URL.
4. Freeze writes on the old app; final export + import; check again.
5. DNS: bookmarks.mobayilo.com → the Worker. news.infiniwa.com → permanent 301, same path
   and query (Redirect Rule, or a route on the Worker if the zone is on Cloudflare).
6. Soak 14 days with Dokploy stopped but kept; then the owner removes the Dokploy service.

## Done when

- [ ] CI green on a PR; deploy workflow dry-run green
- [ ] Production row counts and checksums identical; old URLs answer 301 → new URLs
- [ ] Rollback tested on a preview (DNS back to Dokploy; D1 data exported)

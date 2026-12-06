---
type: Ticket
title: "08 — CI, data move and cutover to bookmarks.mobayilo.com"
description: GitHub Actions with pinned SHAs, the production Postgres → D1 move, the domain cutover with a 301 from news.infiniwa.com, and a rollback plan.
ticket_type: chore
status: in-progress
blocked_by: [03, 04, 07]
branch: chore/ci-cutover
timestamp: 2026-12-06T15:10:00+09:00
---

# 08 — CI, data move and cutover to bookmarks.mobayilo.com

Part of [the map](/docs/rust-agent/map.md) (D3, D6).

## Local part

- [x] `.github/workflows/ci.yml`: fmt, clippy (native + wasm32 core), `cargo test`, web build
  (fails on warnings), `wrangler deploy --dry-run`. `deploy.yml`: `main` → `wrangler deploy`
  + `wrangler d1 migrations apply`; `development` → preview version. Actions pinned to SHAs; actionlint clean.
- [x] Root `wrangler.jsonc` = the Worker. Delete Docker Compose, Dockerfiles, Drizzle, Postgres
  code and the Next.js config. Update README (self-host on Cloudflare), ARCHITECTURE,
  PLANNING, PRD, RUNBOOK, TASKS, and AGENTS.md (replace the Docker Compose and
  `BOARD_API_SECRET` guardrails with the D3/D5 rules).
- [x] RUNBOOK sections: "Cutover", "Rollback", "Postgres → D1 for self-hosters".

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

- [ ] CI green on a PR; deploy workflow dry-run green (local: every CI step passes and
      `wrangler deploy --dry-run` is green; the PR run needs a push)
- [ ] Production row counts and checksums identical; old URLs answer 301 → new URLs
- [ ] Rollback tested on a preview (DNS back to Dokploy; D1 data exported)

## Record (local part, branch `chore/ci-cutover`)

- Actions pinned: `actions/checkout` v7.0.1, `Swatinem/rust-cache` v2.9.3,
  `taiki-e/install-action` v2.90.15, `pnpm/action-setup` v6.1.1, `actions/setup-node`
  v7.2.0 (SHAs in `.github/`). Toolchains in `.github/actions/setup/action.yml`.
- `wrangler` 4.171.0 is a pinned dev dependency; every command runs from the repo root.
- Removed: Dockerfile, both compose files, `.env.example`, Drizzle (`drizzle.config.ts`,
  `db/`, `lib/db.ts`, `lib/schema.ts`, drizzle-orm, drizzle-kit, postgres), `scripts/okf`
  (the Worker serves the OKF export), `docs/deploy/`, `public/`. The last Postgres
  schema is frozen in `scripts/pg-to-d1/postgres-schema.sql` for throwaway databases.
- Data move: `scripts/pg-to-d1/checksum.sh` (row counts + sha256 of (id, url, slug,
  created_at) and of the categories, on Postgres, a psql-only JSON export, or D1) and
  `dry-run.sh` (throwaway Postgres → `pg_dump --data-only` → importer → local D1 →
  checksums → D1 export restored). Fixtures: 14 categories / 10 bookmarks, screenshot
  seed: 13 / 20; both equal on every side; a 1 µs change in one `created_at` is caught.
- Decisions (after the CTO review): previews are the separate Worker `bookmarks-preview`
  (`env.preview` in `wrangler.jsonc`: own D1 `bookmarks-preview`, rate-limit ids 1004/1005,
  own secrets) and never touch production data; the step-2 rehearsal uses a throwaway
  `bookmarks-rehearsal` D1 so production data never reaches the preview either;
  migrations only add (rollback safety); CI fails on merge-conflict markers
  (`scripts/check-conflicts.sh`, `pnpm check:conflicts`); deploy jobs fail early on the
  placeholder D1 id of their environment; the news.infiniwa.com 301 is a Cloudflare Redirect Rule (no code),
  which needs the `infiniwa.com` zone on Cloudflare.

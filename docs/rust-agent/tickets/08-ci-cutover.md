---
type: Ticket
title: "08 — CI, data move and cutover to bookmarks.mobayilo.com"
description: GitHub Actions with pinned SHAs, the production Postgres → D1 move, the domain cutover with a 301 from news.infiniwa.com, and a rollback plan.
ticket_type: chore
status: done
blocked_by: [03, 04, 07]
branch: chore/ci-cutover
timestamp: 2026-12-06T16:14:25+09:00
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

- [x] CI green on a PR (this ticket's closing PR); deploy workflow green on `main` and
      `development` (the deploy step skips with a warning until `CLOUDFLARE_API_TOKEN` is set)
- [x] Production row counts and checksums identical (step 4); the 301 from old URLs is dropped by the owner (step 5)
- [x] Rollback, as changed by the owner's decisions: there is no Dokploy to roll back to (deleted
      at the owner's request) and no preview D1 (free plan, no paid services). Tested instead: the
      D1 export → restore round trip with equal checksums (`dry-run.sh` on the production export),
      and `before-import.sql` + `prod-final.sql` are kept; D1 Time Travel covers the live database.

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

## Cutover progress (owner approved steps 1–3, 2026-12-06)

- **Step 1 (partly):** D1 `bookmarks` created (`5ae6d70b-…`, APAC) with all migrations (12
  categories, 0 bookmarks); id committed. Repo secret `CLOUDFLARE_ACCOUNT_ID` set. Worker secrets
  `OWNER_EMAIL` (aimabled@gmail.com), `ZEPTOMAIL_SEND_MAIL_TOKEN` and `ANTHROPIC_API_KEY` set
  (copied from academy-mobayilo with the owner's approval). Rate-limit ids 1002–1005 are free.
  **Not done:** `bookmarks-preview` — the account is at the free plan's 10-database limit and the
  owner chose no paid services; the `development` deploy now skips with a warning. Repo secret
  `CLOUDFLARE_API_TOKEN` needs the owner (dashboard); until then the deploy workflow skips.
- **Step 2 (done, local rehearsal):** export taken through the Dokploy dashboard terminal of
  `curatedresources-news-cqc0ka-postgres-1` (owner's signed-in browser; no SSH access):
  `pg_dump --data-only` of `categories` + `resources` and `checksum-rows.sql`. Production has
  12 categories and 21 bookmarks. `dry-run.sh prod.sql` → `OK`: every row passes today's rules;
  Postgres, the production rows JSON, local D1 and the restored D1 export all give
  categories `32f73313…`, resources `1ff02103…`. Dokploy autodeploy is on for `main` but watches
  the old repo name `curator-board`, so the push did not redeploy; turn it off before step 4.
- **Step 3 (done):** `development` and `main` pushed (`8da90f1`); first deploy from the local
  wrangler login to https://bookmarks.aimabled.workers.dev (version `7d5ddc96`). Checks: 12
  categories; `/`, `/login`, `/agents`, `/llms.txt`, `/utcp`, agent card, OpenAPI and protected
  resource metadata 200; `/admin` 303 to login; MCP `tools/list` 10 tools; a magic link was
  requested for the owner with no ZeptoMail error in `wrangler tail` (inbox check: owner).
  news.infiniwa.com kept answering 200 after the push. Do not save bookmarks on production before
  step 4 (the importer refuses a database with bookmarks).
- **Step 4 (done):** Dokploy autodeploy turned off; the Telegram bot container
  (`…-agent-1`, the only writer) stopped; board and Postgres left running. Final export through
  the Dokploy terminal (rows unchanged since step 2); `before-import.sql` exported; import into
  production D1. Checksums identical (categories `32f73313…`, resources `1ff02103…`, 12 + 21
  rows); legacy JSON identical on news.infiniwa.com and the Worker for `/api/categories`,
  `/api/resources` and filtered/paged variants. Highest bookmark id: **30**. Backups kept in
  `~/Documents/bookmarks-cutover-2026-12-06/` (owner's machine, not in git).
- **Step 5 (done, with an owner change):** an old proxied A record `bookmarks.mobayilo.com →
  157.245.192.178` (the Dokploy server) blocked the custom domain; deleted with the owner's
  approval; the Worker now serves https://bookmarks.mobayilo.com (custom domain, certificate
  issued, workers.dev off; `env.preview` has `"routes": []` so it can never take the domain).
  All checks green; legacy JSON identical to news.infiniwa.com. **Owner decision:** no 301 from
  news.infiniwa.com — infiniwa.com is on Namecheap DNS, and the owner wants every infiniwa.com
  resource freed, even if news.infiniwa.com then returns an error. This replaces the 301 part of
  D6 and of "Done when".
- **Step 6 (done, owner decision):** no soak. The Dokploy compose `news` (board, Postgres, bot) and
  its volume were deleted on 2026-12-06 at the owner's request, after the final backup was
  checked; news.infiniwa.com now answers 404. Rollback: D1 Time Travel, `before-import.sql`
  and `prod-final.sql` in `~/Documents/bookmarks-cutover-2026-12-06/`.
- Note: `BOARD_API_SECRET` of the old app was read into the agent's session by a too-wide env
  filter; it is retired with the old app (stop the compose, or rotate it if the old app stays).
- **Closed 2026-12-06.** One owner item stays open as a follow-up in `docs/TASKS.md`: the
  `CLOUDFLARE_API_TOKEN` repo secret, so that GitHub deploys `main` (until then deploy with
  `pnpm exec wrangler deploy --env=` from a signed-in machine).

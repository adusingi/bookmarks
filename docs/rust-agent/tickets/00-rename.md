---
type: Ticket
title: "00 — Rename curator-board to Bookmarks"
description: Replace the old curator-board name in package names, docs, metadata and agent instructions; the owner decides the GitHub repo and production names.
ticket_type: chore
status: done
blocked_by: []
branch: chore/rename-bookmark
timestamp: 2026-12-06T10:36:41+09:00
---

# 00 — Rename curator-board to Bookmarks

Part of [the map](/docs/rust-agent/map.md).

## Scope

- The folder was renamed to `~/Documents/Code/p/bookmark` before this plan, and to `~/Documents/Code/p/bookmarks` after ticket 01 (owner, 2026-12-06).
- Rename technical identifiers: `package.json` name, cookie names and HMAC scopes only if
  a migration note says so (changing `curator_admin_session` logs the owner out once: OK),
  the Nominatim `User-Agent`, docs (README, PRD, PLANNING, ARCHITECTURE, RUNBOOK, TASKS,
  CONTRIBUTING, deploy guides), `AGENTS.md` (and its old `/Users/mac3jis/...curator-board`
  absolute links → repo-relative links).
- The display name in the UI and docs follows the owner's answer (see below).
- Do not touch ADR text except a one-line note; ADRs are history.

## Owner questions (CTO asks before the worker starts)

- Product display name ("Bookmark", "Bookmarks", or keep "Curator Board").
  **Answer (2026-12-06): "Bookmarks"** in the UI and docs. It matches the domain bookmarks.mobayilo.com.
- Rename the GitHub repo `adusingi/curator-board` → `adusingi/bookmark` (GitHub redirects the old URL).
  **Answer (2026-12-06): done by the CTO, as `adusingi/bookmarks`.** Use `https://github.com/adusingi/bookmarks` everywhere.
- The footer link "clone this project" follows the repo answer.
  **Answer:** it points to `https://github.com/adusingi/bookmarks`.
- Technical identifiers: first the singular `bookmark`. **Changed by the owner (2026-12-06): use `bookmarks` everywhere**: package name, cookies, storage keys, crates `bookmarks-*`, the CLI `bookmarks`, Cloudflare resources, the local folder. Applied on `chore/bookmarks-naming`.

## Done when

- [x] `git grep -i -E 'curator.?board'` returns only ADRs, the log, and lines kept on purpose (listed in the PR summary)
- [x] `pnpm lint` and `pnpm build` green; the UI shows the new display name
- [x] Owner told: Claude Code memory from the old path does not move by itself

## Outcome

- Display name "Bookmarks" in the board eyebrow, `<title>`, README and docs. Repo links point to
  `https://github.com/adusingi/bookmarks`. `package.json` name is `bookmark` (lockfile unchanged).
- `AGENTS.md`: new title, repo-relative links, the naming rule, and a "Read First" pointer to this map.
  The Docker Compose, `BOARD_API_SECRET` and Telegram guardrails stay until ticket 08.
- Admin cookie `curator_admin_session` → `bookmark_admin_session`, HMAC scope →
  `bookmark-admin-session`. **The owner is logged out once** after deploy and must log in again.
- localStorage keys `curator-board-theme` / `curator-board-location` → `bookmark-theme` /
  `bookmark-location`. Visitors lose a saved theme or weather location once.
- Nominatim User-Agent → `bookmark/1.0`. Bot greeting and log lines say "Bookmarks bot".
- OKF export root heading → "Bookmarks — Knowledge Bundle"; export source label → "the Bookmarks
  database". Ticket 01 golden fixtures of `lib/okf/render.ts` must be regenerated after merge.
- Removed a stale `.gitattributes` line for the missing `docs/curator-board-test-guide.md`.
- Gate: `pnpm install --frozen-lockfile`, `pnpm lint`, `pnpm exec tsc --noEmit`, `pnpm build` all green.

### Kept on purpose (`git grep -i -E 'curator.?board'`)

- `docs/adr/*`, `docs/rust-agent-migration-prompt.md`, `docs/rust-agent/*`: history.
- `AGENTS.md`: the rule that forbids the old name (names it on purpose).
- `docker-compose.yml`, `docker-compose.prod.yml` (`name: curator-board`, Postgres
  `curator_board` user/password/db), `.env.example`, `docs/RUNBOOK.md`,
  `docs/deploy/deploy-docker.md`, `docs/deploy/install-guide.md`: compose project and database
  names. Production data lives in them; ticket 08 removes them.

### Follow-up: plural names (owner, 2026-12-06)

On `chore/bookmarks-naming` all `bookmark` technical identifiers above became `bookmarks`:
`package.json` name, cookie `bookmarks_admin_session`, HMAC scope `bookmarks-admin-session`,
storage keys `bookmarks-theme` / `bookmarks-location`, User-Agent `bookmarks/1.0`, and the
planned crates, CLI and D1 database. Nothing was deployed with the singular names, so users
see no extra change.

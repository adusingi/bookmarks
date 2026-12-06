---
type: Ticket
title: "00 — Rename curator-board to bookmark"
description: Replace the old curator-board name in package names, docs, metadata and agent instructions; the owner decides the GitHub repo and production names.
ticket_type: chore
status: todo
blocked_by: []
branch: chore/rename-bookmark
timestamp: 2026-12-06T10:16:05+09:00
---

# 00 — Rename curator-board to bookmark

Part of [the map](/docs/rust-agent/map.md).

## Scope

- The folder is already `~/Documents/Code/p/bookmark` (done before this plan).
- Rename technical identifiers: `package.json` name, cookie names and HMAC scopes only if
  a migration note says so (changing `curator_admin_session` logs the owner out once: OK),
  the Nominatim `User-Agent`, docs (README, PRD, PLANNING, ARCHITECTURE, RUNBOOK, TASKS,
  CONTRIBUTING, deploy guides), `AGENTS.md` (and its old `/Users/mac3jis/...curator-board`
  absolute links → repo-relative links).
- The display name in the UI and docs follows the owner's answer (see below).
- Do not touch ADR text except a one-line note; ADRs are history.

## Owner questions (CTO asks before the worker starts)

- Product display name ("Bookmark", "Bookmarks", or keep "Curator Board").
- Rename the GitHub repo `adusingi/curator-board` → `adusingi/bookmark` (GitHub redirects the old URL).
- The footer link "clone this project" follows the repo answer.

## Done when

- [ ] `git grep -i -E 'curator.?board'` returns only ADRs, the log, and lines kept on purpose (listed in the PR summary)
- [ ] `pnpm lint` and `pnpm build` green; the UI shows the new display name
- [ ] Owner told: Claude Code memory from the old path does not move by itself

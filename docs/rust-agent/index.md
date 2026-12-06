---
okf_version: "0.1"
type: Index
title: Bookmarks — Rust Worker + agent-ready
description: Bundle for moving curator-board (renamed Bookmarks) to one Rust Cloudflare Worker on D1 that people and AI agents can use (REST, UTCP, MCP, A2A card, CLI).
timestamp: 2026-12-06T13:45:00+09:00
---

# Bookmarks — Rust Worker + agent-ready

- [Map — the plan, decisions and order of work](/docs/rust-agent/map.md)
- Tickets
  - [00 — Rename curator-board to Bookmarks](/docs/rust-agent/tickets/00-rename.md)
  - [01 — Golden fixtures + bookmarks-core crate](/docs/rust-agent/tickets/01-fixtures-core.md)
  - [02 — Rust Worker + D1 + tool registry + REST](/docs/rust-agent/tickets/02-worker-d1-rest.md)
  - [03 — Server-rendered UI: askama + vanilla TS](/docs/rust-agent/tickets/03-ui.md)
  - [04 — Capture: bookmarklet, /save page, iOS Shortcut](/docs/rust-agent/tickets/04-capture.md)
  - [05 — Human auth: magic link, Google, password fallback](/docs/rust-agent/tickets/05-human-auth.md)
  - [06 — Agent auth: personal tokens + MCP OAuth](/docs/rust-agent/tickets/06-agent-auth.md)
  - [07 — Agent surface: UTCP, MCP, agent card, llms.txt](/docs/rust-agent/tickets/07-agent-surface.md)
  - [08 — CI, data move and cutover](/docs/rust-agent/tickets/08-ci-cutover.md)
  - [09 — Distribution and usage metrics](/docs/rust-agent/tickets/09-distribution-metrics.md)
  - [10 — The bookmarks CLI](/docs/rust-agent/tickets/10-cli.md)
- [Ticket 03 screenshot diff](/docs/rust-agent/screenshots/DIFF.md)
- [CTO brief](/docs/rust-agent-migration-prompt.md)
- [Log](/docs/rust-agent/log.md)

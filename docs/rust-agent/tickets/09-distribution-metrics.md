---
type: Ticket
title: "09 — Distribution and usage metrics"
description: Analytics Engine usage data without personal data, an MCP Registry entry, a "Use with your AI" page, and a launch kit.
ticket_type: feature
status: done
blocked_by: [08]
branch: feat/distribution-metrics
timestamp: 2026-12-06T21:41:14+09:00
---

# 09 — Distribution and usage metrics

Part of [the map](/docs/rust-agent/map.md).

## Scope

- Analytics Engine data points per call: surface (REST/UTCP/MCP/UI/bookmarklet/Shortcut),
  tool, status, latency. No URLs, titles, IPs or tokens.
- `server.json` for the MCP Registry + `/.well-known/mcp-registry-auth`.
- `/agents` page: how to add Bookmarks to Claude, ChatGPT, Cursor; the bookmarklet; the iOS Shortcut; tokens.
- Launch kit in `docs/marketing/` (post drafts, screenshots, a short demo script).
- Self-host notes: an install's owner can publish their own instance or keep it private.

## Done when

- [x] A query in the RUNBOOK shows calls per surface and tool for the last 7 days
- [x] `server.json` validates against the registry schema; publishing waits for the owner
- [x] `/agents` page reviewed on desktop and mobile
- [ ] Owner, after the cutover: Analytics read token and the RUNBOOK queries on real
      data; `mcp-publisher login dns` + `publish`; launch posts (`docs/marketing/`)

## Result (2026-12-06, branch `feat/distribution-metrics`, local part)

- **Metrics**: `crates/bookmarks-worker/src/usage/` through `Host::write_usage`
  (fire and forget; no-op without the binding). Binding `BOOKMARKS_USAGE`, datasets
  `bookmarks_usage` / `bookmarks_usage_preview`. Data point: `index1` = `blob1`
  surface (`rest`, `utcp`, `mcp`, `cli`, `ui`, `bookmarklet`, `shortcut`, `legacy`,
  `discovery`), `blob2` tool, `blob3` `ok`/`error`, `double1` HTTP status, `double2`
  latency ms. Every text field is a `&'static str` from closed lists, so request text
  cannot reach it; `tests/usage.rs` checks the shape and that URL, title, IP, user
  agent, query and token never appear. Shortcut = `X-Bookmarks-Surface: shortcut`
  (added to the `/capture` steps); UI = the header from our scripts or
  `X-CSRF-Token`; bookmarklet = `/save`. Queries: RUNBOOK "Usage metrics".
- **Registry**: `server.json`, name `com.mobayilo/bookmarks` (decision: reuse the
  owner's existing DNS proof on mobayilo.com, as world-time does, so no new key; the
  HTTP route `/.well-known/mcp-registry-auth` from `MCP_REGISTRY_AUTH` stays as the
  fallback, which needs the name `com.mobayilo.bookmarks/bookmarks`). Validated
  offline against the vendored 2025-12-11 schema (`tests/registry.rs`,
  `pnpm registry:validate` refreshes it).
- **/agents**: `pages/agents.rs` + `templates/agents.html` + `web/src/styles/agents.css`;
  board frame, footer theme switcher, tool list from the registry; screenshots in
  [DIFF.md](/docs/rust-agent/screenshots/DIFF.md). `llms.txt` and the agent card are
  unchanged: `/agents` is for people, agents already have those documents.
- **Launch kit**: [docs/marketing/](/docs/marketing/index.md).

## Publish (2026-12-06, owner approved)

- MCP Registry: `com.mobayilo/bookmarks` 0.1.0 published (DNS proof on mobayilo.com, world-time's
  key) and listed as `active`.
- `/agents` CLI install line is now `brew install adusingi/tap/bookmarks`.
- Left for the owner: the Analytics read token and the RUNBOOK queries; production launch
  screenshots (`pnpm screenshots:agents https://bookmarks.mobayilo.com`); the launch posts.

**Closed 2026-12-06** at the owner's request. The owner-only items (Analytics read token and the RUNBOOK queries, launch posts, and the CI deploy token) moved to [issue #14](https://github.com/adusingi/bookmarks/issues/14).

---
type: Ticket
title: "09 — Distribution and usage metrics"
description: Analytics Engine usage data without personal data, an MCP Registry entry, a "Use with your AI" page, and a launch kit.
ticket_type: feature
status: todo
blocked_by: [08]
branch: feat/distribution-metrics
timestamp: 2026-12-06T10:36:31+09:00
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

- [ ] A query in the RUNBOOK shows calls per surface and tool for the last 7 days
- [ ] `server.json` validates against the registry schema; publishing waits for the owner
- [ ] `/agents` page reviewed on desktop and mobile

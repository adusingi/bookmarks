---
type: Ticket
title: "10 — The bookmarks CLI"
description: An agent-friendly bookmarks CLI on bookmarks-tools, with --json, exit codes, examples in --help and no prompts, shipped by GitHub Releases and Homebrew.
ticket_type: feature
status: todo
blocked_by: [08]
branch: feat/cli
timestamp: 2026-12-06T10:36:31+09:00
---

# 10 — The bookmarks CLI

Part of [the map](/docs/rust-agent/map.md) (D7).

## Scope

- Crate `crates/bookmarks-cli`: commands generated from `bookmarks-tools` (`bookmarks save <url>`,
  `search`, `list`, `get`, `delete`, `categories`, `export okf <dir>`), plus `bookmarks login`
  (paste a PAT or device-style browser flow; stored in the OS keychain, `BOOKMARK_TOKEN` env wins)
  and `--server` for self-hosters.
- Follow the `cli-for-agents` skill: `--json`, stable exit codes, examples in `--help`, stdin
  for URLs, `--dry-run` for writes, no prompts when not a TTY.
- GitHub Releases (macOS arm64/x86_64, Linux) and a Homebrew tap; publishing waits for the owner.

## Done when

- [ ] Drift test: every registry tool has a CLI command
- [ ] Integration tests against `wrangler dev`
- [ ] `bookmarks export okf` output equals the Worker's zip content

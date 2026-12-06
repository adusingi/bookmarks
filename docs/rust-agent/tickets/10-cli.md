---
type: Ticket
title: "10 — The bookmark CLI"
description: An agent-friendly bookmark CLI on bookmark-tools, with --json, exit codes, examples in --help and no prompts, shipped by GitHub Releases and Homebrew.
ticket_type: feature
status: todo
blocked_by: [08]
branch: feat/cli
timestamp: 2026-12-06T10:16:05+09:00
---

# 10 — The bookmark CLI

Part of [the map](/docs/rust-agent/map.md) (D7).

## Scope

- Crate `crates/bookmark-cli`: commands generated from `bookmark-tools` (`bookmark save <url>`,
  `search`, `list`, `get`, `delete`, `categories`, `export okf <dir>`), plus `bookmark login`
  (paste a PAT or device-style browser flow; stored in the OS keychain, `BOOKMARK_TOKEN` env wins)
  and `--server` for self-hosters.
- Follow the `cli-for-agents` skill: `--json`, stable exit codes, examples in `--help`, stdin
  for URLs, `--dry-run` for writes, no prompts when not a TTY.
- GitHub Releases (macOS arm64/x86_64, Linux) and a Homebrew tap; publishing waits for the owner.

## Done when

- [ ] Drift test: every registry tool has a CLI command
- [ ] Integration tests against `wrangler dev`
- [ ] `bookmark export okf` output equals the Worker's zip content

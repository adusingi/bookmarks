---
type: Ticket
title: "10 — The bookmarks CLI"
description: An agent-friendly bookmarks CLI on bookmarks-tools, with --json, exit codes, examples in --help and no prompts, shipped by GitHub Releases and Homebrew.
ticket_type: feature
status: done
blocked_by: [08]
branch: feat/cli
timestamp: 2026-12-06T16:10:49+09:00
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

- [x] Drift test: every registry tool has a CLI command
- [x] Integration tests against `wrangler dev`
- [x] `bookmarks export okf` output equals the Worker's zip content
- [x] Owner: first release (tag `cli-v0.1.0`) and the Homebrew tap (RUNBOOK "Release the CLI")

## Result (local part, branch `feat/cli`)

- `crates/bookmarks-cli`, binary `bookmarks`; usage, commands, JSON shapes and exit codes
  in its [README](/crates/bookmarks-cli/README.md).
- Commands are built at run time from `bookmarks_tools::TOOLS` (REST binding + input
  schema); `src/spec.rs` adds the command words, positionals, flag names and examples.
  A new tool becomes a command at once (`bookmarks <tool-name>`); the drift test then asks
  for its spec.
- Login: paste a PAT (`login`, `--with-token`, `--token`), checked, stored in the OS keychain
  per server (`keyring` 4); `BOOKMARKS_TOKEN` wins. The ticket's `BOOKMARK_TOKEN` became
  the plural `BOOKMARKS_TOKEN` (naming rule; the same name as in the UTCP manual). The
  device-style browser flow is a follow-up (`docs/TASKS.md`).
- `login` and `status` use a new Worker route `GET /api/v1/token` (auth introspection, not a
  registry tool; listed in `bookmarks_tools::EXTRA_ROUTES` so OpenAPI documents it and the
  drift tests allow exactly it): `{kind, scope, name?, expires_at?, resource?}`, never the
  token; 401 with the `WWW-Authenticate` challenge.
- Release: `.github/workflows/release-cli.yml` on `cli-v*` tags (macOS arm64/x86_64,
  Linux x86_64/arm64 static musl), `scripts/cli-dist.sh`,
  `packaging/homebrew/bookmarks.rb` + `render.sh`. Not run: publishing is the owner's.

## Release (2026-12-06, owner approved)

- Tag `cli-v0.1.0` on `main` (`89d9d6a`); "Release CLI" workflow green: macOS arm64 + x86_64,
  Linux musl arm64 + x86_64, `SHA256SUMS`, release published.
- Homebrew: `Formula/bookmarks.rb` added to the existing public tap `adusingi/homebrew-tap`
  (README row added); `brew install adusingi/tap/bookmarks` and `brew test bookmarks` pass;
  the installed binary lists production bookmarks.

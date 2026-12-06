---
type: Brief
title: Positioning and facts
description: The one-line pitch, who Bookmarks is for, and the facts every launch text may claim (with where each is proven), plus what not to claim.
tags: [marketing, positioning]
timestamp: 2026-12-06T15:20:00+09:00
---

# Positioning and facts

**One line:** Your bookmarks, open to your AI. Save in one click, ask your agent later.

**For:** people who save links while they read and later want their AI assistant to
find them ("What did I save about D1 last month?") or save one for them ("Save this
page under Japan"). Developers who want a small, self-hosted, agent-ready app to
copy.

## Facts we may claim

| Claim | Proof in the repo |
|---|---|
| Open source (see `LICENSE`) | `LICENSE` |
| One Rust Cloudflare Worker and one D1 database; sized for the Workers free plan | `wrangler.jsonc`, `docs/ARCHITECTURE.md` |
| MCP (Streamable HTTP) with OAuth 2.1 built in, plus UTCP, REST + OpenAPI 3.1, an A2A card and `llms.txt` | `crates/bookmarks-worker/README.md`, tests `agent_*`, `mcp_*` |
| All of them generated from one tool registry (10 tools); drift tests keep them equal | `crates/bookmarks-tools`, `tests/agent_drift.rs` |
| Reading is public; writing needs the owner (OAuth or a personal access token) | ADR 0003, `tests/mcp_auth.rs` |
| One-click save: a bookmarklet (works on strict-CSP pages) and an iOS Share Sheet Shortcut | `/capture`, `scripts/screenshots/bookmarklet-check.ts` |
| AI picks the category with your own Anthropic or OpenAI key, or files it under "other" without one | `crates/bookmarks-worker/src/enrich/` |
| Every bookmark is an Open Knowledge Format (OKF v0.1) concept; export the board as a bundle | ADR 0004, `export_okf` |
| Usage is measured without personal data (surface, tool, status, latency only) | `crates/bookmarks-worker/src/usage/`, `tests/usage.rs` |
| Ten colour themes, keyboard theme switcher | `web/src/themes.ts` |

## Do not claim

- "Listed in the MCP Registry" before `mcp-publisher publish` has run.
- A Homebrew install or CLI downloads before the CLI release (ticket 10) exists.
- "Works with ChatGPT on every plan": ChatGPT Pro gets read tools only; Business and
  Enterprise need an admin (OpenAI's help page).
- Multi-user accounts: one owner per install.
- Numbers of users or calls until the usage queries show them.

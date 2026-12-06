# AGENTS.md — Bookmarks

Instructions for AI assistants working in this repository.

## Read First

Before starting work, review these files in this order:

1. [`docs/rust-agent/map.md`](docs/rust-agent/map.md) for the active migration plan (Rust Worker on Cloudflare) and its tickets.
2. [`docs/TASKS.md`](docs/TASKS.md) for the next active work item and any follow-ups already recorded.
3. [`docs/PLANNING.md`](docs/PLANNING.md) for architecture, constraints, and phased delivery.
4. [`docs/PRD.md`](docs/PRD.md) for product requirements and scope.
5. [`README.md`](README.md) for repo-facing setup and usage instructions.
6. [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) if it exists. This file should be generated or refreshed with the `architecture` skill when a comprehensive architecture document is needed.

If those files disagree, prefer `PRD.md` for product intent, `PLANNING.md` for implementation direction, and `TASKS.md` for immediate execution tracking.

## Product Context

- This repo is the open-source Bookmarks project (GitHub: `adusingi/bookmarks`, served at bookmarks.mobayilo.com).
- Use "Bookmarks" as the product name in UI text and docs. Use `bookmarks` for technical identifiers too: package name, cookies, storage keys, crates (`bookmarks-*`), the CLI, Cloudflare resource names. Do not reintroduce "Curator Board" or legacy "Resources" naming in docs, metadata, config defaults, or UI text unless a specific technical identifier still requires it.
- The current release supports one owner per installed copy. Reads are public; writes need the owner.
- Capture is the bookmarklet (`/save`, a same-origin POST with CSRF; a GET never writes) and the iOS Shortcut (`/api/v1` with a personal access token). Agents use MCP, UTCP and REST, all generated from the one tool registry (`crates/bookmarks-tools`).
- Human sessions and machine credentials (personal access tokens, OAuth for MCP) must remain separate.
- The project must continue to work without an AI provider key by falling back to category `other`.

## Branch Rules

- `development` is the default working branch.
- `main` is a protected release branch and must only move forward from `development`.
- Do not do implementation work directly on `main`.
- If the user asks for feature isolation, branch from `development` using `feat/<name>` or `fix/<name>`.
- Do not delete local or remote branches unless the user explicitly approves it.
- Do not push to `main` without explicit user approval.

## Delivery Rules

- Make the smallest complete change that solves the task.
- Keep changes aligned with the current roadmap instead of reopening settled product decisions.
- When you complete work that changes behavior, update the relevant docs in the same task when practical.
- When you finish a coherent feature slice or completed issue, commit it unless the user explicitly asks you not to.
- If the user asks for architecture documentation, use the `architecture` skill to create or refresh [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
- When you finish a tracked task, mark it complete in [`docs/TASKS.md`](docs/TASKS.md). If you discover additional necessary work, add a follow-up item in the appropriate phase.

## Code Standards

- Rust: `cargo fmt`, clippy with `-D warnings` (native, and wasm32 for core, tools and worker). TypeScript stays strict; avoid `any` unless there is a strong, documented reason.
- Validate external inputs at boundaries.
- Keep modules focused and easy to scan.
- As a guideline, prefer files under 300 lines; treat files over 500 lines as refactor candidates when touched materially.
- Avoid browser exposure of machine secrets.
- Prefer explicit server-side auth checks for admin behavior.

## Repo-Specific Guardrails

- The canonical deployment is one Cloudflare Worker + D1 (`wrangler.jsonc` at the repo root), deployed by `.github/workflows/deploy.yml`. Do not reintroduce Docker, Postgres, a Node server or a bot.
- Human sign-in is a magic link to `OWNER_EMAIL` (ZeptoMail HTTP API), Google when its secrets are set, and `ADMIN_PASSWORD` only as the fallback while no email provider is set. It gives a session cookie; cookie writes need the CSRF token. Never WorkOS.
- Agents and scripts use personal access tokens (hashed in D1, scopes `read`/`write`) or OAuth 2.1 tokens for MCP. `/mcp` ignores the session cookie, and a token can never make or revoke tokens or sign in to the admin pages.
- Never expose a token or secret to the browser: no token in HTML, JavaScript, `localStorage` or URLs, except the one-time display of a new personal token to the signed-in owner.
- Secrets go in `wrangler secret put` (or `.dev.vars` locally), never in `wrangler.jsonc`.
- D1 migrations only add (tables, columns, indexes): they run before the new code, and the code from before them must keep working, so a Worker rollback stays safe.
- Previews never touch production data: `development` deploys the separate Worker `bookmarks-preview` (`--env preview`) with its own D1, rate limiters and secrets.
- Never commit merge-conflict markers; `pnpm check:conflicts` (also in CI) catches them.
- Keep AI categorization provider-agnostic. Without a key the category is `other`.
- Optional enrichment failures must not block a save.

## Verification

- Run the narrowest relevant checks for the changed area first. The full set is in [`docs/RUNBOOK.md`](docs/RUNBOOK.md) ("Checks"), the same as CI; run `actionlint` after editing `.github/`.
- If you cannot run verification, say so clearly.
- Do not claim a path is production-ready unless the code and docs in this repo support that statement.

## Preferred Task Pattern

1. Confirm the current branch and working tree state.
2. Read the relevant task and implementation files.
3. Make the smallest coherent set of edits.
4. Verify behavior with targeted checks.
5. Update `docs/TASKS.md` and adjacent docs when needed.
6. Summarize changes, verification, and any remaining risk.

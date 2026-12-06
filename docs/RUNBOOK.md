---
type: Runbook
title: RUNBOOK — Bookmarks
description: Operational notes for Bookmarks on Cloudflare (one Rust Worker + D1) — local setup, checks, CI and deploy, the one-time cutover from Dokploy, rollback, releasing the CLI, Postgres → D1 for self-hosters, owner login recovery, revoking agent access, usage metrics and publishing to the MCP Registry.
timestamp: 2026-12-06T17:02:54+09:00
---

# RUNBOOK — Bookmarks

Bookmarks is one Rust Cloudflare Worker (`crates/bookmarks-worker`) with one D1
database (`bookmarks`). The Worker serves the pages, `/api/v1`, the legacy GET API,
sign-in, OAuth, `/mcp`, `/utcp` and the agent documents. `wrangler.jsonc` is at the
repo root: run every `wrangler` command there, as `pnpm exec wrangler …` (the
version pinned in `package.json`).

**Owner's last steps after the move** (sign in, Claude, iPhone Shortcut, bookmarklet, API
tokens): [runbook/owner-guide.md](runbook/owner-guide.md).

## Ports at a glance

| What | Port | URL |
|---|---|---|
| `wrangler dev` (Worker + local D1) | 8787 | http://localhost:8787 |

## First-time local setup

Tools: Rust 1.99.1 with `wasm32-unknown-unknown`, `worker-build` 0.9.0
(`cargo install worker-build --version 0.9.0 --locked`), Node 24, pnpm 12.21.

```bash
pnpm install
cp .dev.vars.example .dev.vars          # set OWNER_EMAIL and ADMIN_PASSWORD (12+ chars)
pnpm exec wrangler d1 migrations apply bookmarks --local
pnpm exec wrangler dev                  # web build + worker-build, serves :8787
```

Without `ZEPTOMAIL_SEND_MAIL_TOKEN` the magic link is printed in the `wrangler dev`
log, and the password form works. Optional sample data (the frozen fixtures):

```bash
cargo run -p bookmarks-pg-to-d1 -- fixtures/pg/dump.sql --out /tmp/import.sql
pnpm exec wrangler d1 execute bookmarks --local --file /tmp/import.sql
```

Local D1 state is in `.wrangler/` (gitignored). Delete it to start again.

## Checks (the same as CI)

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p bookmarks-core -p bookmarks-tools -p bookmarks-worker \
  --target wasm32-unknown-unknown -- -D warnings
cargo test --locked --workspace
pnpm lint && pnpm typecheck && pnpm web:build     # the build must print no warning
pnpm exec wrangler deploy --dry-run --env= --outdir /tmp/bookmarks-worker          # production
pnpm exec wrangler deploy --dry-run --env=preview --outdir /tmp/bookmarks-preview  # preview
pnpm check:conflicts                             # no merge-conflict markers
actionlint                                       # after editing .github/
scripts/pg-to-d1/dry-run.sh                      # Postgres → D1 move, locally
bash scripts/cli-e2e.sh                          # the CLI against wrangler dev (not in CI)
```

## D1 database

```bash
pnpm exec wrangler d1 migrations list bookmarks --remote
pnpm exec wrangler d1 execute bookmarks --remote --command "SELECT count(*) FROM resources"
pnpm exec wrangler d1 export bookmarks --remote --output bookmarks-$(date +%Y%m%d).sql   # backup
pnpm exec wrangler d1 time-travel info bookmarks                                         # restore points
```

New migrations go in `migrations/` (`NNNN_name.sql`) and must only add (tables,
columns, indexes): `deploy.yml` applies them before the new code, and the code from
before a migration must keep working, so a Worker rollback stays safe.

The preview has its own database: use `bookmarks-preview` with `--env preview` in the
commands above (for example `pnpm exec wrangler d1 migrations list bookmarks-preview --remote --env preview`).

## CI and deploy (GitHub Actions)

| Event | Workflow | What runs |
|---|---|---|
| Pull request, push to a feature branch | `ci.yml` | no conflict markers (`pnpm check:conflicts`), fmt, clippy (native + wasm32), test, lint, typecheck, web build (no warnings), `wrangler deploy --dry-run` for production and preview |
| Push to `development` | `deploy.yml` | the CI checks, then `d1 migrations apply bookmarks-preview --remote --env preview` and `wrangler deploy --env preview` |
| Push to `main` | `deploy.yml` | the CI checks, then `d1 migrations apply bookmarks --remote` and `wrangler deploy` |

- The preview is a separate Worker, `bookmarks-preview`
  (`https://bookmarks-preview.<subdomain>.workers.dev`), with its own D1
  `bookmarks-preview`, its own rate limiters (namespace ids 1004, 1005) and its own
  secrets (`pnpm exec wrangler secret put <NAME> --env preview`). It never reads or
  writes production data; test writes, tokens and OAuth there.
- Repository secrets: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`. The deploy job
  stops with an error while they are missing or while `wrangler.jsonc` has the
  placeholder D1 id of its environment. The jobs use the GitHub environments `production` and `preview`
  (created on the first run; add protection rules there if you want them).
- Every action is pinned to a commit SHA. Tool versions are pinned in
  `.github/actions/setup/action.yml` (Rust 1.99.1, worker-build 0.9.0,
  wasm-bindgen-cli 0.2.130, Node 24, pnpm 12.21.0). Bump them with your local tools.
- Release: `git push origin development`, then
  `git switch main && git merge --ff-only development && git push origin main`.
- Manual deploy from a logged-in machine (`pnpm exec wrangler login`):
  `pnpm exec wrangler d1 migrations apply bookmarks --remote && pnpm exec wrangler deploy --env=`
  (`--env=` is the production top level; `--env preview` the preview).

## Cutover: news.infiniwa.com (Dokploy) → bookmarks.mobayilo.com (owner, one time)

Moved to [runbook/cutover.md](runbook/cutover.md).

## Rollback

Moved to [runbook/cutover.md](runbook/cutover.md).

## Release the CLI

The `bookmarks` CLI (`crates/bookmarks-cli`) ships as GitHub Release archives
and a Homebrew formula. `.github/workflows/release-cli.yml` runs on a tag
`cli-v<version>`: it checks the tag against `crates/bookmarks-cli/Cargo.toml`,
runs the CLI tests, opens a draft release, builds four archives with
`scripts/cli-dist.sh` (macOS arm64 and x86_64 on `macos-15`; Linux x86_64 and
arm64 as static musl binaries on `ubuntu-24.04` and `ubuntu-24.04-arm`),
smoke-tests them, uploads each with its `.sha256`, writes `SHA256SUMS` and
publishes the release. It needs no secret (the job's `GITHUB_TOKEN` writes the release).

Owner steps:

1. **Check locally**, on the commit you will tag (on `main`, after a normal
   release from `development`):
   ```bash
   cargo test --locked -p bookmarks-cli
   bash scripts/cli-e2e.sh                          # every command against wrangler dev
   bash scripts/cli-dist.sh aarch64-apple-darwin dist && tar -tzf dist/bookmarks-*.tar.gz
   ```
2. **Version.** Set `version` in `crates/bookmarks-cli/Cargo.toml` (first
   release: `0.1.0`, already set), commit, merge to `main`.
3. **Tag and push** (this publishes):
   `git tag -a cli-v0.1.0 -m "bookmarks CLI 0.1.0" && git push origin cli-v0.1.0`.
   Watch Actions → "Release CLI". A failed run leaves a draft release: fix,
   delete the tag (`git push origin :cli-v0.1.0`) and the draft, tag again.
4. **Homebrew tap** (first time): create the public repo `adusingi/homebrew-tap`
   with a `Formula/` folder.
5. **Formula**, every release (needs `gh` signed in):
   ```bash
   bash packaging/homebrew/render.sh 0.1.0 > ../homebrew-tap/Formula/bookmarks.rb
   cd ../homebrew-tap && brew audit --strict --formula Formula/bookmarks.rb   # optional
   git add Formula/bookmarks.rb && git commit -m "bookmarks 0.1.0" && git push
   brew install adusingi/tap/bookmarks && brew test bookmarks && bookmarks --version
   ```
6. **Check** on a clean machine: `bookmarks status`, `bookmarks login`, `bookmarks
   save <url> --dry-run`.

The CLI is not published to crates.io (`publish = false` for the workspace).

## Postgres → D1 for self-hosters

For installs of the old Docker Compose version (Next.js + Postgres + Telegram bot):

1. Deploy the new version without data: README "Self-host on Cloudflare" (D1, migrations,
   secrets, `wrangler deploy`). Do not save bookmarks yet.
2. Export the old database (from the old compose folder):
   ```bash
   docker compose exec -T postgres sh -c 'pg_dump -U "$POSTGRES_USER" --data-only --no-owner --table=categories --table=resources "$POSTGRES_DB"' > dump.sql
   docker compose exec -T postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -XAt' < scripts/pg-to-d1/checksum-rows.sql > pg-rows.json
   ```
3. Rehearse locally: `scripts/pg-to-d1/dry-run.sh dump.sql` (needs Postgres client and
   server tools, `jq` and Rust) must end with `OK`.
4. Import and prove it:
   ```bash
   cargo run -p bookmarks-pg-to-d1 -- dump.sql --out import.sql --report import-report.md
   pnpm exec wrangler d1 execute bookmarks --remote --file import.sql
   scripts/pg-to-d1/checksum.sh pg-json pg-rows.json
   scripts/pg-to-d1/checksum.sh d1 --remote          # must print the same two lines
   ```
5. What changes: the Telegram bot and `BOARD_API_SECRET` are gone. Save with the
   bookmarklet or the iOS Shortcut, and give agents a personal access token
   (`/admin/tokens`) or OAuth (`/mcp`). `ADMIN_PASSWORD` is only the fallback sign-in;
   the owner signs in by magic link to `OWNER_EMAIL`.
6. Stop the old compose stack; keep its volume until you are sure.

See [`scripts/pg-to-d1/README.md`](../scripts/pg-to-d1/README.md) for what the importer keeps.

## Owner login recovery

The Worker signs the owner in by magic link to `OWNER_EMAIL` (ZeptoMail) or by
Google. If email fails (ZeptoMail down, token revoked, mail lost) and Google is
not set up, use the `ADMIN_PASSWORD` fallback. The password works only while no
email provider is set. Run from the repo root:

```bash
# 1. Set a password of 12 or more characters.
pnpm exec wrangler secret put ADMIN_PASSWORD
# 2. Turn the email provider off, so the password form appears on /login.
pnpm exec wrangler secret delete ZEPTOMAIL_SEND_MAIL_TOKEN
```

3. Open `/login` and use "Sign in with password".
4. When email works again: `pnpm exec wrangler secret put ZEPTOMAIL_SEND_MAIL_TOKEN`
   (this turns the password off again), then `pnpm exec wrangler secret delete ADMIN_PASSWORD`.

With no email provider, a magic-link request also writes the link to the Worker
log (Workers Observability, or `pnpm exec wrangler tail`). Only the Cloudflare
account owner can read it.

To sign out every browser: `pnpm exec wrangler d1 execute bookmarks --remote
--command "UPDATE sessions SET revoked_at = unixepoch() * 1000 WHERE revoked_at IS NULL"`.

## Revoke all agent access

Personal access tokens (`bkm_…`) and OAuth connections (MCP clients:
access tokens `bkma_…`, refresh tokens `bkmr_…`) are listed on
`/admin/tokens`. To end one, press its **Revoke** button. To end every
token and every connected app at once, press **Revoke all agent access**
on the same page. Browser sessions stay signed in.

If you cannot sign in (or suspect a leaked database copy), revoke everything
from the command line (repo root):

```bash
pnpm exec wrangler d1 execute bookmarks --remote --command "UPDATE personal_tokens SET revoked_at = unixepoch() * 1000 WHERE revoked_at IS NULL"
pnpm exec wrangler d1 execute bookmarks --remote --command "DELETE FROM oauth_tokens; UPDATE oauth_grants SET revoked_at = unixepoch() * 1000 WHERE revoked_at IS NULL"
```

Connected apps must then ask for consent again; scripts need a new token.
The database stores only SHA-256 hashes of tokens, so a copy of it cannot be
used to call the API.

## Usage metrics (ticket 09)

Moved to [runbook/distribution.md](runbook/distribution.md).

## Publish to the MCP Registry (owner, ticket 09)

Moved to [runbook/distribution.md](runbook/distribution.md).

## Troubleshooting

- **Deploy job: "Set the CLOUDFLARE_API_TOKEN …" or "placeholder D1 database_id".**
  Cutover step 1 is not done.
- **`d1 execute … import.sql` fails on a FOREIGN KEY.** The database already has
  bookmarks: the import runs once, on a fresh database (it replaces the 12 seeded categories).
- **`wrangler dev` cannot sign in.** Check `.dev.vars` (`OWNER_EMAIL`; `ADMIN_PASSWORD`
  12+ characters with no `ZEPTOMAIL_SEND_MAIL_TOKEN`).
- **`429` while testing.** The rate limits are 60 API calls and 5 sign-ins per minute per IP.

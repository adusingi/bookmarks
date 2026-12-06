---
type: Runbook
title: RUNBOOK — Bookmarks
description: Operational notes for Bookmarks on Cloudflare (one Rust Worker + D1) — local setup, checks, CI and deploy, the one-time cutover from Dokploy, rollback, releasing the CLI, Postgres → D1 for self-hosters, owner login recovery, revoking agent access, usage metrics and publishing to the MCP Registry.
timestamp: 2026-12-06T15:40:00+09:00
---

# RUNBOOK — Bookmarks

Bookmarks is one Rust Cloudflare Worker (`crates/bookmarks-worker`) with one D1
database (`bookmarks`). The Worker serves the pages, `/api/v1`, the legacy GET API,
sign-in, OAuth, `/mcp`, `/utcp` and the agent documents. `wrangler.jsonc` is at the
repo root: run every `wrangler` command there, as `pnpm exec wrangler …` (the
version pinned in `package.json`).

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

Production today: Docker Compose (Next.js board, Postgres, Telegram bot) on Dokploy at
host.infiniwa.com, domain news.infiniwa.com. Do the steps in order; each one is safe
to stop after. Until step 5, readers still use Dokploy. Before you start, run the
local rehearsal: `scripts/pg-to-d1/dry-run.sh` must end with `OK`.

**1. Token, secrets, both databases.**
```bash
pnpm exec wrangler login
pnpm exec wrangler d1 create bookmarks           # its database_id → top-level d1_databases in wrangler.jsonc
pnpm exec wrangler d1 create bookmarks-preview   # its database_id → env.preview.d1_databases
# commit both ids on development
pnpm exec wrangler d1 migrations apply bookmarks --remote
pnpm exec wrangler d1 migrations apply bookmarks-preview --remote --env preview
gh secret set CLOUDFLARE_API_TOKEN               # dashboard → API Tokens → "Edit Cloudflare Workers"
                                                 # + Account › D1 › Edit + Zone › Workers Routes › Edit (mobayilo.com)
gh secret set CLOUDFLARE_ACCOUNT_ID
for s in OWNER_EMAIL ZEPTOMAIL_SEND_MAIL_TOKEN ANTHROPIC_API_KEY SUPADATA_API_KEY; do
  pnpm exec wrangler secret put "$s"             # production; answer yes if it offers to create the Worker
  pnpm exec wrangler secret put "$s" --env preview   # the preview Worker bookmarks-preview
done                                             # optional: GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET, OPENAI_API_KEY
```
Confirm that no other Worker in the account uses rate-limit `namespace_id` 1002–1005
(world-time uses 1001); else pick free numbers in `wrangler.jsonc`. For Google on the
preview, add `https://bookmarks-preview.<subdomain>.workers.dev/login/google/callback`.
Check: `pnpm exec wrangler d1 execute bookmarks --remote --command "SELECT count(*) FROM categories"` → 12
(the same for `bookmarks-preview --env preview`); `pnpm exec wrangler secret list` and
`pnpm exec wrangler secret list --env preview` show the names.

**2. Export production and rehearse into a throwaway D1.** On host.infiniwa.com
(`<pg>` = the Postgres container, `docker ps --format '{{.Names}}' | grep postgres`;
`<user>`/`<db>` = `POSTGRES_USER`/`POSTGRES_DB` of the Dokploy compose, probably `curator_board`):
```bash
docker exec <pg> pg_dump -U <user> --data-only --no-owner --table=categories --table=resources <db> > prod.sql
docker exec -i <pg> psql -U <user> -d <db> -XAt < checksum-rows.sql > prod-rows.json   # file from scripts/pg-to-d1/
```
Copy both files to your machine, then:
```bash
scripts/pg-to-d1/dry-run.sh prod.sql           # local: must end with OK
cargo run -p bookmarks-pg-to-d1 -- prod.sql --out import.sql --report import-report.md
pnpm exec wrangler d1 create bookmarks-rehearsal       # not in wrangler.jsonc; deleted below
for f in migrations/*.sql; do pnpm exec wrangler d1 execute bookmarks-rehearsal --remote --file "$f"; done
pnpm exec wrangler d1 execute bookmarks-rehearsal --remote --file import.sql
scripts/pg-to-d1/checksum.sh pg-json prod-rows.json
D1_DATABASE=bookmarks-rehearsal scripts/pg-to-d1/checksum.sh d1 --remote
pnpm exec wrangler d1 export bookmarks-rehearsal --remote --output rehearsal.sql   # rollback rehearsal (below)
pnpm exec wrangler d1 delete bookmarks-rehearsal
```
The rehearsal uses its own database, so production data never reaches the preview
Worker (whose database `bookmarks-preview` holds only test data).
Check: the two outputs are identical (row counts and sha256 of
(id, url, slug, created_at) and of the categories). Read `import-report.md`: every
row is imported; the listed rows only break today's stricter rules.

**3. First deploy, on workers.dev.** On `development`: set `"workers_dev": true` in
`wrangler.jsonc`, commit, push, then fast-forward `main` and push it (see "Release").
Check: both Actions runs are green; with `W=https://bookmarks.<subdomain>.workers.dev`:
`curl -s $W/api/categories | jq ".data | length"` → 12; `$W/` and `$W/login` load; the magic
link arrives from `noreply@mobayilo.com`; `curl -s $W/mcp -H 'content-type: application/json'
-d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | jq '.result.tools | length'` → 10.
Test writes (save, edit, tokens, MCP OAuth) on the preview Worker, not here: the
import in step 4 runs once, on a production database without bookmarks (it refuses
one that has them). Signing in here is fine.

**4. Freeze writes, final export, import.** In Dokploy stop the `agent` service (the
Telegram bot, the only writer) and make no admin edits. The board keeps serving reads.
Repeat the two `docker exec` commands of step 2 (`prod-final.sql`, `prod-final-rows.json`), then:
```bash
cargo run -p bookmarks-pg-to-d1 -- prod-final.sql --out import.sql --report import-report.md
pnpm exec wrangler d1 export bookmarks --remote --output before-import.sql
pnpm exec wrangler d1 execute bookmarks --remote --file import.sql
scripts/pg-to-d1/checksum.sh pg-json prod-final-rows.json
scripts/pg-to-d1/checksum.sh d1 --remote
diff <(curl -s https://news.infiniwa.com/api/categories) <(curl -s $W/api/categories)
diff <(curl -s https://news.infiniwa.com/api/resources) <(curl -s $W/api/resources)
```
Check: the checksum outputs are identical and both `diff`s print nothing. Write down
the highest bookmark id (`SELECT max(id) FROM resources`); rollback needs it.

**5. DNS.** Note the current DNS record of `news.infiniwa.com` (rollback needs it).
- bookmarks.mobayilo.com → the Worker: add
  `"routes": [{ "pattern": "bookmarks.mobayilo.com", "custom_domain": true }]` and set
  `"workers_dev": false` in `wrangler.jsonc`; commit on `development`, release to
  `main`. Wrangler creates the DNS record and the certificate. If you use Google
  sign-in, add `https://bookmarks.mobayilo.com/login/google/callback` to the OAuth client.
- news.infiniwa.com → 301: the `infiniwa.com` zone must be on Cloudflare (if it is not,
  add it on the free plan first: this is the only path that keeps working after Dokploy
  is gone). Set the `news` record to Proxied (keep its target, the Dokploy server). Rules →
  Redirect Rules → Create: filter `(http.host eq "news.infiniwa.com")`, URL redirect,
  Dynamic, `concat("https://bookmarks.mobayilo.com", http.request.uri.path)`,
  status 301, Preserve query string on.

Check: `curl -sI 'https://news.infiniwa.com/?category=japan'` → `301` and
`location: https://bookmarks.mobayilo.com/?category=japan`; the same for
`/api/resources?q=rust`; `https://bookmarks.mobayilo.com/` serves the board.

**6. Soak 14 days.** Stop the Dokploy compose (board, Postgres, bot) but keep it and
its volume. Keep `prod-final.sql` and `before-import.sql` safe. Daily: Workers
Observability (errors, CPU time per request against the 10 ms free-plan limit).
After 14 quiet days the owner removes the Dokploy service and its volume and revokes
the Telegram bot token (BotFather). The preview Worker and its database stay; they
serve every `development` push from now on.

## Rollback

- **A bad Worker release.** `pnpm exec wrangler deployments list`, then
  `pnpm exec wrangler rollback <version-id> --message "why"`. Always give the version
  id: development uploads versions too. A rollback restores code and assets, not
  data or migrations. Then revert the bad commit on `main`, or the next deploy brings it back.
- **Bad data in D1.** Export first (`wrangler d1 export … --output now.sql`), then
  `pnpm exec wrangler d1 time-travel restore bookmarks --timestamp <RFC 3339 time>`
  (restore points: `time-travel info`; 7 days on the free plan, 30 on paid).
- **Back to Dokploy** (during the soak, after step 5):
  1. Export D1 first: `pnpm exec wrangler d1 export bookmarks --remote --output rollback-$(date +%Y%m%dT%H%M).sql`.
  2. List what was saved after the import (max id from step 4):
     `pnpm exec wrangler d1 execute bookmarks --remote --command "SELECT id, url, title, created_at FROM resources WHERE id > <max id> ORDER BY id"`.
  3. Start the Dokploy compose (Postgres, board, bot).
  4. Disable the news.infiniwa.com Redirect Rule (the record still points at Dokploy),
     or restore the DNS record you noted. Check: `curl -sI https://news.infiniwa.com/` → 200.
  5. Remove the custom domain: delete `routes` from `wrangler.jsonc`, commit, release
     (or Worker → Settings → Domains & Routes → remove; then commit the config
     change, so CI does not add it again).
  6. Save the URLs from step 2 again through the Telegram bot.
- **Rehearse it** before step 5: restore the D1 export from step 2 into an empty local
  D1 and compare it with production Postgres (`dry-run.sh` does the same with local data):
  ```bash
  pnpm exec wrangler d1 execute bookmarks --local --persist-to /tmp/rehearsal --file rehearsal.sql
  scripts/pg-to-d1/checksum.sh d1 --local --persist-to /tmp/rehearsal   # = checksum.sh pg-json prod-rows.json
  ```
  Then toggle a Redirect Rule on a test hostname (on: `curl -sI` → 301; off: the origin answers).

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

Every API call writes one Workers Analytics Engine data point (binding
`BOOKMARKS_USAGE`; dataset `bookmarks_usage`, the preview Worker writes to
`bookmarks_usage_preview`). Columns, all fixed words or numbers, never a URL,
title, query, IP, user agent or token:

| Column | Meaning |
|---|---|
| `index1`, `blob1` | surface: `rest`, `utcp`, `mcp`, `cli`, `ui`, `bookmarklet`, `shortcut`, `legacy`, `discovery` |
| `blob2` | tool (`save_bookmark`, …), an MCP method (`tools/list`, …), a route name (`openapi`, `get_token_info`, `manual`, `weather`, …) or `unknown` |
| `blob3` | `ok` or `error` (HTTP ≥ 400, a JSON-RPC error, or an MCP tool result with `isError`) |
| `double1` | HTTP status |
| `double2` | latency in ms (the Workers clock moves only on I/O, so this is I/O time: D1, enrichment, AI) |

The first data point creates the dataset; there is nothing to create by hand. If a
deploy fails on the binding, turn Analytics Engine on once in the dashboard
(Storage & databases → Analytics Engine) and deploy again. A copy without the
binding writes nothing and works the same.

**Read token (owner, once).** My Profile → API Tokens → Create Custom Token:
*Account → Account Analytics → Read*, this account only. Then:

```bash
export CLOUDFLARE_ACCOUNT_ID=<account id>       # dashboard → Workers & Pages → right column
export CF_ANALYTICS_TOKEN=<the read token>
aq() {   # run one SQL query against the Analytics Engine SQL API
  curl -s "https://api.cloudflare.com/client/v4/accounts/$CLOUDFLARE_ACCOUNT_ID/analytics_engine/sql" \
    -H "Authorization: Bearer $CF_ANALYTICS_TOKEN" --data-binary "$1"
}
```

Data points can be sampled at high volume: count with `SUM(_sample_interval)`, not
`count()`. Data is kept for three months.

```bash
# Calls per surface and tool, last 7 days
aq "SELECT blob1 AS surface, blob2 AS tool, SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY surface, tool ORDER BY calls DESC FORMAT JSON"

# Error rate per surface, last 7 days
aq "SELECT blob1 AS surface,
           SUM(if(blob3 = 'error', _sample_interval, 0)) / SUM(_sample_interval) AS error_rate,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY surface ORDER BY calls DESC FORMAT JSON"

# Latency p50 / p95 per tool (ms), last 7 days
aq "SELECT blob2 AS tool,
           quantileExactWeighted(0.5)(double2, _sample_interval) AS p50_ms,
           quantileExactWeighted(0.95)(double2, _sample_interval) AS p95_ms,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '7' DAY
    GROUP BY tool ORDER BY calls DESC FORMAT JSON"

# Calls per day and surface, last 30 days
aq "SELECT toStartOfInterval(timestamp, INTERVAL '1' DAY) AS day, blob1 AS surface,
           SUM(_sample_interval) AS calls
    FROM bookmarks_usage WHERE timestamp > NOW() - INTERVAL '30' DAY
    GROUP BY day, surface ORDER BY day, surface FORMAT JSON"
```

For the preview Worker, query `bookmarks_usage_preview`. How a surface is told
apart: `crates/bookmarks-worker/src/usage/classify.rs` (the UTCP manual, the CLI,
the admin and the Shortcut send `X-Bookmarks-Surface`; Shortcuts built before
ticket 09 lack the header and count as `rest`).

## Publish to the MCP Registry (owner, ticket 09)

The entry is `server.json` at the repo root: name `com.mobayilo/bookmarks`, remote
`streamable-http` at `https://bookmarks.mobayilo.com/mcp`. Publish after cutover
step 5 (the registry checks that the URL answers). Keys and tokens stay in the
password manager, never in git.

1. **Check the entry.** `pnpm registry:validate` fetches the schema that
   `server.json` names and runs `tests/registry.rs` (schema + name, version and URL
   match the Worker). It also runs in CI on the vendored copy.
2. **Prove the domain.** The `com.mobayilo/*` namespace needs a proof for
   `mobayilo.com`. If world-time's DNS proof is in place (a `v=MCPv1` TXT record on
   `mobayilo.com`, key `~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem`),
   reuse it:
   ```bash
   brew install mcp-publisher
   K=~/.config/mobayilo/mcp-registry/mobayilo-com-ed25519.pem
   dig +short TXT mobayilo.com | grep MCPv1          # must print the record
   mcp-publisher login dns --domain mobayilo.com \
     --private-key "$(openssl pkey -in $K -noout -text | sed -n '/priv:/,/pub:/p' | sed '1d;$d' | tr -d ' :\n')"
   ```
   **HTTP proof instead** (no DNS change; grants only `com.mobayilo.bookmarks/*`, so
   first set `"name": "com.mobayilo.bookmarks/bookmarks"` in `server.json` and in
   `tests/registry.rs`). OpenSSL 3+ is needed (LibreSSL has no Ed25519):
   ```bash
   K=~/.config/mobayilo/mcp-registry/bookmarks-ed25519.pem
   mkdir -p "$(dirname $K)" && openssl genpkey -algorithm Ed25519 -out $K && chmod 600 $K
   echo "v=MCPv1; k=ed25519; p=$(openssl pkey -in $K -pubout -outform DER | tail -c 32 | base64)" \
     | pnpm exec wrangler secret put MCP_REGISTRY_AUTH
   curl -s https://bookmarks.mobayilo.com/.well-known/mcp-registry-auth   # the v=MCPv1 line
   mcp-publisher login http --domain bookmarks.mobayilo.com \
     --private-key "$(openssl pkey -in $K -noout -text | sed -n '/priv:/,/pub:/p' | sed '1d;$d' | tr -d ' :\n')"
   ```
   Without the secret the route answers 404, so a copy claims nothing.
3. **Publish.**
   ```bash
   mcp-publisher publish
   curl -s 'https://registry.modelcontextprotocol.io/v0/servers?search=com.mobayilo' | jq '.servers[].server.name'
   ```
   The login expires; log in again before each publish. For a new release, raise
   `version` in `server.json` and in `crates/bookmarks-tools/Cargo.toml` together (the
   test checks they match), deploy, then publish again.
4. **Launch.** Texts in `docs/marketing/` (index: `docs/marketing/index.md`). Before
   posting, connect one real client from https://bookmarks.mobayilo.com/agents.

## Troubleshooting

- **Deploy job: "Set the CLOUDFLARE_API_TOKEN …" or "placeholder D1 database_id".**
  Cutover step 1 is not done.
- **`d1 execute … import.sql` fails on a FOREIGN KEY.** The database already has
  bookmarks: the import runs once, on a fresh database (it replaces the 12 seeded categories).
- **`wrangler dev` cannot sign in.** Check `.dev.vars` (`OWNER_EMAIL`; `ADMIN_PASSWORD`
  12+ characters with no `ZEPTOMAIL_SEND_MAIL_TOKEN`).
- **`429` while testing.** The rate limits are 60 API calls and 5 sign-ins per minute per IP.

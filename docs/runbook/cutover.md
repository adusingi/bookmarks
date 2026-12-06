---
type: Runbook
title: "RUNBOOK — cutover and rollback"
description: The one-time move from news.infiniwa.com (Dokploy + Postgres) to bookmarks.mobayilo.com (Worker + D1), with checks, and how to roll back.
timestamp: 2026-12-06T15:19:24+09:00
---

# RUNBOOK — cutover and rollback

Part of [the RUNBOOK](../RUNBOOK.md).

## Cutover: news.infiniwa.com (Dokploy) → bookmarks.mobayilo.com (owner, one time)

Production today: Docker Compose (Next.js board, Postgres, Telegram bot) on Dokploy at
host.infiniwa.com, domain news.infiniwa.com. Do the steps in order; each one is safe
to stop after. Until step 5, readers still use Dokploy. Before you start, run the
local rehearsal: `scripts/pg-to-d1/dry-run.sh` must end with `OK`.

**This install (2026-12-06): free plan, no paid services.** The account is at the free
plan's limit of 10 D1 databases, so `bookmarks-preview` and `bookmarks-rehearsal` do not
exist. The `development` deploy skips with a warning (placeholder id). Step 2 rehearses
locally only: `scripts/pg-to-d1/dry-run.sh prod.sql` (Postgres → importer → local D1 →
export → restore, checksums on every side). Step 4 still compares the production
checksums and keeps `before-import.sql`. To get a preview later, delete an unused D1
database and create `bookmarks-preview`.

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

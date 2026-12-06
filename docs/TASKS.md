# TASKS.md — Bookmarks
*Active development tracker*
*Last updated: 2026-12-06*
*Current sprint: UI polish and operational stability*

---

## 🌍 Open-Source Cleanup — 2026-06-05

### Completed
- [x] Reposition the repo docs from commercial product language to open-source project language
- [x] Remove commercial delivery and release-packaging documents
- [x] Remove internal handoff and release-finalization notes that should not live in the public repo
- [x] Remove the repo-private deploy workflow
- [x] Add lightweight contributor guidance
- [x] Add maintainer support/donation mention in the README
- [x] Remove unused default static assets
- [x] Restyle the public board to a simpler editorial layout while keeping built-in themes

### Follow-up
- [x] Add Buy Me a Coffee link — https://www.buymeacoffee.com/adusingi
- [ ] Decide whether to add a public issue template and discussion guidelines

---

## 🔐 Ingestion and Auth

- [x] Admin login uses `ADMIN_PASSWORD`
- [x] Admin pages and admin mutations are protected by session auth
- [x] Browser-side use of `BOARD_API_SECRET` for admin flows is removed
- [x] Category create/edit works behind admin session auth
- [x] Ingestion works with no AI provider configured
- [x] No-provider fallback assigns category `other`
- [x] Provider-agnostic categorization interface exists

### Remaining
- [x] Keep default metadata extraction working without enrichment keys (Rust Worker: `crates/bookmarks-worker/tests/save.rs` `no_ai_key_gives_other_and_page_metadata`, `social_uses_supadata_then_falls_back_to_the_page` no-key case)
- [x] Preserve optional rich social/video enrichment path (`save.rs` `social_uses_supadata_then_falls_back_to_the_page` (Supadata with `SUPADATA_API_KEY`), `youtube_uses_oembed`)
- [x] Ensure enrichment failure never blocks ingestion (`save.rs` `unreachable_page_still_saves_with_the_domain`, `ai_failures_fall_back_to_other`, `social_uses_supadata_then_falls_back_to_the_page`)

---

## 🤖 Runtime

- [x] TypeScript/Node Telegram bot is the primary ingestion runtime
- [x] Telegram link-capture workflow remains behaviorally equivalent
- [x] Bot config and deployment align with the current Node-first stack

---

## 📦 Deployment and Docs

- [x] Docker full-stack deployment path is documented
- [x] Separate bot deployment guide exists
- [x] Env examples distinguish required vs optional secrets

### Remaining
- [ ] Refresh deployment docs again after the next live verification pass
- [x] Add contributor-oriented verification notes for common local checks (`docs/RUNBOOK.md` "Checks"; `CONTRIBUTING.md` links it)

---

---

## 🛠️ Session — 2026-06-05

### Completed
- [x] Fix dotenv load order in `agent/main.ts` so `agent/.env` wins over root `.env` (fixed 401 Unauthorized from bot)
- [x] Fix Telegram bot URL regex to accept bare domains (e.g. `projecteuler.net`) — auto-prepends `https://`
- [x] Remove board-shell background box and structural borders for seamless page blending
- [x] Add GitHub and Buy Me a Coffee footer links inside board-shell footer bar
- [x] Unify footer: GitHub/BMC links (left) + theme switcher (right) in one row
- [x] Mobile: hamburger menu for category filters, hide link-meta at ≤640px
- [x] Fix Docker build: add `public/.gitkeep` so empty public/ dir is tracked by git
- [x] Update GitHub repo About section: description + 7 topics

---

## 📚 OKF-native resources — 2026-06-17

### Completed
- [x] Resources are validated as OKF v0.1 concepts before entering the DB (`lib/okf/concept.ts`, `POST /api/resources`)
- [x] Schema carries OKF fields (`type`, `tags`, `slug`); migration `0001` + `db:backfill` backfill existing rows
- [x] `pnpm okf:export` projects the OKF-native DB into the `knowledge/` markdown bundle (git-ignored)
- [x] ADR `0004-okf-native-resources.md`

### Follow-up
- [ ] `tags` are auto-derived from category for now — add multi-tagging (AI-suggested or manual) later (no schema change needed)
- [x] Search UI/endpoint over the OKF concepts: board search and `search_bookmarks` (REST `/api/v1`, MCP, UTCP, CLI); the Telegram bot was removed in ticket 04
- [ ] Decide if/how to publish the `knowledge/` bundle (e.g. CI export from the prod DB) for GitHub browsability

---

## 🦀 Rust Worker + agent-ready migration — 2026-12-06

Plan: [`docs/rust-agent/map.md`](rust-agent/map.md) (OKF bundle, tickets 00–10). Ticket status lives in each ticket's frontmatter.

- [x] Plan bundle written and merged into `development`
- [x] 02 worker + D1 (branch `feat/bookmarks-worker`). Follow-ups: production D1 `database_id` and rate-limit `namespace_id` (08); refuse unknown JSON fields in tool inputs (07); read real CPU time in Workers Observability after the first deploy (08)
- [x] 05 human auth (branch `feat/human-auth`). Follow-ups: owner checks a real magic-link email from `noreply@mobayilo.com`; confirm the `AUTH_RATE_LIMITER` `namespace_id` 1003 (08); set `OWNER_EMAIL`, `ZEPTOMAIL_SEND_MAIL_TOKEN` and optional Google secrets and add the Google redirect URI `<origin>/login/google/callback` (08); session list/revoke UI (06)
- [x] 06 agent auth (branch `feat/agent-auth`). Follow-ups: `/admin/tokens` linked from the admin (done in 03); owner connects Claude (custom connector) once a public URL is up (07/08); MCP Inspector 2.18.0 web UI completed the OAuth flow against `wrangler dev` on 2026-12-06 (ticket 06 result); session list/revoke UI (still open from 05)
- [x] 03 UI (branch `feat/askama-ui`). Follow-ups: owner approves the screenshot diff (`docs/rust-agent/screenshots/DIFF.md`); the board Docker image no longer builds (Next.js removed) — Docker goes in 08; session list/revoke UI (still open from 05)
- [x] 07 agent surface (branch `feat/agent-surface`): `/mcp`, `/utcp`, A2A card, `llms.txt`; unknown input fields refused (02 follow-up done). Follow-ups: discovery `<link>` tags in the page head (done in 03); owner connects Claude (custom connector) to the public `/mcp` and runs the full OAuth flow there (08); metrics read `X-Bookmarks-Surface` and MCP usage (09); MCP Registry `server.json` (09)
- [x] 08 local part (branch `chore/ci-cutover`): `ci.yml` + `deploy.yml` (pinned SHAs, actionlint clean), root `wrangler.jsonc`, Docker/Drizzle/Postgres code removed, separate preview Worker + D1 (`--env preview`), CI conflict-marker check, `scripts/pg-to-d1/checksum.sh` + `dry-run.sh` (local dry run: checksums equal), README/ARCHITECTURE/PLANNING/PRD/AGENTS/RUNBOOK rewritten for Cloudflare
- [x] 04 capture (branch `feat/capture`): `/capture` (bookmarklet + iOS Shortcut steps), `/save` (CSRF + same-origin POST), admin links as cards below 900 px, Telegram bot removed. Follow-ups: owner builds the Shortcut on an iPhone, checks Safari and X share sheets, and puts its iCloud link in `pages::capture::ICLOUD_SHORTCUT_URL`; owner uses the bookmarklet once in Safari and Chrome on a strict-CSP site
- [ ] 08 owner-gated steps (RUNBOOK "Cutover" 1–6): API token + repo secrets, `wrangler d1 create bookmarks` and `bookmarks-preview` and their ids in `wrangler.jsonc`, Worker secrets for production and `--env preview`, confirm rate-limit ids 1002–1005; export production from Dokploy and rehearse into a throwaway `bookmarks-rehearsal` D1; first deploy on workers.dev; freeze + final import + checksums; DNS + 301 from news.infiniwa.com; 14-day soak, then remove Dokploy. Also: read real CPU time in Workers Observability (02); connect Claude to the public `/mcp` (07); rollback rehearsal on the preview
- [x] 10 CLI local part (branch `feat/cli`): `crates/bookmarks-cli` (binary `bookmarks`, commands built from the registry, keychain login, `--json`/`--dry-run`, exit codes 0–7), drift + request tests, `scripts/cli-e2e.sh` against wrangler dev, `release-cli.yml` + `scripts/cli-dist.sh` + Homebrew template. Follow-ups: owner publishes (RUNBOOK "Release the CLI": tag `cli-v0.1.0`, create `adusingi/homebrew-tap`, render the formula); metrics count `X-Bookmarks-Surface: cli` (09); device-style browser login (`bookmarks login --web`, an OAuth flow for the CLI) if pasting a token proves awkward
- [x] 09 distribution + metrics local part (branch `feat/distribution-metrics`): Analytics Engine data point per API call (`usage/`; surface, tool, outcome, status, latency; no personal data; no-op without the binding; `cli` and `get_token_info` counted), `server.json` (`com.mobayilo/bookmarks`) validated in `tests/registry.rs`, `/.well-known/mcp-registry-auth`, public `/agents` page (footer + `/capture` link, screenshots in DIFF.md), RUNBOOK "Usage metrics" + "Publish to the MCP Registry", README self-host notes, `docs/marketing/` launch kit. Follow-ups: owner makes the Analytics read token and runs the queries after the cutover; owner publishes with `mcp-publisher` (DNS proof on mobayilo.com) (done 2026-12-06: `com.mobayilo/bookmarks` 0.1.0 active) and posts the launch texts; reshoot launch screenshots on production (`pnpm screenshots:agents`); once CLI releases exist, swap the `/agents` install line (`pages::agents::snippets::CLI_INSTALL`) to Homebrew (done 2026-12-06 after `cli-v0.1.0`); 2026-12-06: `crates/bookmarks-worker/README.md` (~540 lines) and `docs/RUNBOOK.md` (~470) are over the size guideline — split the worker README per area (auth, agent surface, capture, metrics) into `crates/bookmarks-worker/docs/` and the RUNBOOK's cutover/rollback into its own file — done 2026-12-06: `crates/bookmarks-worker/docs/{auth,agent-surface}.md`, `docs/runbook/{cutover,distribution}.md`; every file now under 300 lines
- [ ] 2026-12-06 follow-up (from the MCP Inspector run): the Inspector's "Schema portability" check warns on every optional tool field because nullable fields use `type: ["string","null"]` (legal JSON Schema, not an error). Decide whether `bookmarks-tools` should emit `anyOf: [{type},{type:null}]` or plain optional fields for clients with a single-`type` dialect (Gemini function declarations); it changes REST/OpenAPI/MCP/UTCP schemas together, so update the drift tests in the same change
- [ ] 00 rename · 01 core · 02 worker + D1 · 03 UI · 04 capture · 05 human auth · 06 agent auth · 07 agent surface · 08 cutover · 09 distribution · 10 CLI

---

## 🌱 Later

- [ ] WhatsApp ingestion evaluation
- [ ] Multi-user admin accounts
- [ ] Hosted version evaluation
- [ ] Owner, 2026-12-06: create a Cloudflare API token ("Edit Cloudflare Workers" + Account › D1 › Edit + Zone › Workers Routes › Edit on mobayilo.com) and `gh secret set CLOUDFLARE_API_TOKEN`, so pushes to `main` deploy by themselves (ticket 08 follow-up; tracked in issue #14)

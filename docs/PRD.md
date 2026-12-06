# PRD.md — Bookmarks
*Product Requirements Document*
*Last updated: 2026-12-06*

---

## 1. Product Vision

**Bookmarks** is an open-source place for the links you save while you read. Saving
takes one click; Bookmarks reads the page, picks a category and publishes the link on
your own clean board. Later you ask your AI agent: "What did I save about D1 last
month?" or "Save this page under Japan."

> "Save while you read. Find it later — yourself or through your agent."

Bookmarks is an open-source self-hosted project. It runs on the owner's own Cloudflare
account; the maintainer's install is bookmarks.mobayilo.com.

---

## 2. Target Users

| Persona | Who | Key Need |
|---|---|---|
| **Owner** | The one person who saves and edits links on an install | Fast capture, simple admin, agent access to their own data |
| **Agent** | An AI client acting for the owner (Claude, MCP or UTCP clients, scripts) | Clear tools, safe auth, stable responses |
| **Public Reader** | Visitors of the board | A clean, filterable list of links |
| **Self-Hoster** | A developer who runs their own copy | A short Cloudflare deploy path, no servers to run |

---

## 3. Operating Model

- Open-source repository; community contributions welcome; optional donations.
- One install = one Cloudflare Worker + one D1 database, on the operator's account.
- One owner per install. Reads are public; writes need the owner.
- The operator sets their own secrets: owner email, email provider, optional Google,
  optional AI and metadata keys.

---

## 4. Core Requirements

### 4.1 Capture
- A desktop bookmarklet opens a small save window with the page's URL, title and
  description and the suggested category; the owner can change them and saves.
- Saving from the window is a same-origin POST with CSRF protection; a GET never writes.
- An iOS share-sheet Shortcut saves with a personal access token; the app has a setup page.
- A known URL shows "already saved" instead of a duplicate (save is an upsert by URL).

### 4.2 Public board
- Newest first, category filter, search, title, source domain, description, date,
  category and share action. No login to read.
- Built-in themes, remembered per browser; works without JavaScript.

### 4.3 Owner admin
- Sign in by magic link to `OWNER_EMAIL`; Google when configured; `ADMIN_PASSWORD`
  only as the fallback while no email provider is set.
- Edit and delete bookmarks; create and edit categories.
- Create and revoke personal access tokens; see and revoke connected OAuth apps.

### 4.4 Agent access
- REST (`/api/v1`, OpenAPI), MCP (`/mcp`, OAuth 2.1), UTCP (`/utcp`), an A2A agent
  card and `llms.txt`, all describing the same tools.
- Read tools are public; write tools need a `write` token or OAuth grant.
- Tokens are never exposed to the browser; human sessions and agent tokens stay separate.

### 4.5 AI categorization and metadata
- Provider-agnostic (Anthropic, OpenAI, none). No key → category `other`.
- Metadata from the page head; optional Supadata/YouTube for social and video links.
- An enrichment failure never blocks a save.

### 4.6 Data
- Every bookmark is a valid OKF v0.1 concept; the whole board exports as an OKF bundle.
- The move from the old Postgres app keeps every id, URL, slug, date, category and tag.
- The old public URLs and GET API keep working (301 from news.infiniwa.com; same JSON).

### 4.7 Deployment
- Self-host on Cloudflare: create D1, apply migrations, set secrets, `wrangler deploy`.
- CI checks every change; `main` deploys production, `development` a separate preview
  Worker with its own database.

---

## 5. Out of Scope (Current Release)

- Telegram, WhatsApp, email-to-save, Android share target, browser extension
- Multi-user accounts and hosted SaaS accounts
- Billing or payments inside the product

---

## 6. Roadmap Themes

| Theme | Scope | Status |
|---|---|---|
| **Rust Worker + D1** | One Worker, D1, askama UI, legacy API kept | Done (tickets 01–03) |
| **Auth** | Magic link, Google, sessions; personal tokens and OAuth 2.1 | Done (05, 06) |
| **Agent surface** | MCP, UTCP, A2A card, `llms.txt` from one registry | Done (07) |
| **Capture** | Bookmarklet, `/save`, iOS Shortcut; Telegram removed | Done (04; owner iPhone check open) |
| **Cutover** | CI/CD, Postgres → D1, bookmarks.mobayilo.com, 301 | In progress (08; owner steps open) |
| **Distribution** | MCP Registry, usage metrics, CLI | In progress (09, 10: local part; publishing waits for the owner) |

---

## 7. User Stories

1. As the owner, I want to save the page I am reading with one click, so that capture does not break my reading.
2. As the owner, I want to save from the iOS share sheet, so that links from apps reach my board.
3. As the owner, I want my agent to search and save bookmarks for me, so that I can find things by asking.
4. As the owner, I want to give an agent a scoped token and revoke it later, so that I stay in control.
5. As the owner, I want to sign in with a magic link, so that I have no password to manage.
6. As the owner, I want ingestion to work without an AI key, so that a missing key never blocks a save.
7. As the owner, I want to edit bookmarks and categories in the admin, so that I can fix titles and categories.
8. As a reader, I want old links to keep working, so that shared URLs do not break.
9. As a self-hoster, I want to deploy to my own Cloudflare account with a few commands, so that I run no server.
10. As a self-hoster of the old version, I want to move my Postgres data without loss, so that I can upgrade.
11. As a contributor, I want one tool registry and clear docs, so that changes stay consistent across surfaces.

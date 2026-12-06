---
type: Ticket
title: "04 — Capture: bookmarklet, /save page, iOS Shortcut"
description: Replace Telegram capture with a desktop bookmarklet and save page (same-origin POST + CSRF) and an iOS share-sheet Shortcut that uses a personal token.
ticket_type: feature
status: done
blocked_by: [05, 06]
branch: feat/capture
timestamp: 2026-12-06T19:16:03+09:00
---

# 04 — Capture: bookmarklet, /save page, iOS Shortcut

Part of [the map](/docs/rust-agent/map.md) (D8).

## Scope

- **Bookmarklet:** a `javascript:` link on the `/agents` (or `/capture`) page. It opens
  `/save?url=&title=&description=` in a small window with the page's own URL, title and
  meta description (cut to the core limits).
- **`/save` page:** needs the owner session (redirect to login and back). Shows the prefilled
  fields and the AI-suggested category; the owner can change them. Saving is a same-origin
  POST with a CSRF token (double-submit or synchronizer); **GET never writes**. Closes the
  window after save; shows "already saved" for a known URL.
- **iOS Shortcut:** setup page with an iCloud link or step-by-step build instructions and a
  "create token" button (scope `write`, from ticket 06). The Shortcut POSTs
  `/api/v1/bookmarks` with `Authorization: Bearer`. Test it on a real iPhone (owner).
- Remove `agent/`, grammy, the bot Dockerfile and the Telegram docs.

## Done when

- [x] Bookmarklet works in Chrome, Safari and Firefox on a page with a strict CSP (it opens a window; it does not inject script) — Playwright 1.65 in Chromium, Firefox and WebKit (Safari's engine): pass (`pnpm bookmarklet:check`, see below)
- [x] CSRF test: a cross-site POST to `/save` fails; a GET to `/save` never writes (`tests/capture.rs`)
- [x] Owner confirms the Shortcut saves from the Safari and X share sheets (2026-12-06, real iPhone, ready-made signed Shortcut)
- [x] No Telegram code or env var is left (`git grep -i telegram` only in history docs)

## Result (2026-12-06, branch `feat/capture`)

- `/capture` (owner session; linked from the admin header next to "Agent access"):
  the draggable bookmarklet, a "make the bookmark by hand" fallback with the code,
  the iOS Shortcut build steps, a button to `/admin/tokens` for a `write` token,
  and a curl test. The iCloud link has a marked place:
  `pages::capture::ICLOUD_SHORTCUT_URL` (owner, on an iPhone).
- `/save`: prefilled form, AI-suggested category (or `other` with the reason),
  "Already saved" + Update for a known URL; POST with the session's CSRF token,
  refused when `Sec-Fetch-Site` is not `same-origin` or `Origin` is another site
  (or `null`); after a save the window closes itself. Works without JavaScript.
- `/admin`: below 900 px the links table is stacked cards (the CTO's 375 px finding).
- Removed: `agent/` (bot, Dockerfile, env example), grammy, dotenv,
  `docs/deploy/deploy-bot.md`. The bot's pure parser functions moved to
  `scripts/fixtures/legacy-parser.ts`, because the golden fixtures are generated
  from them (`pnpm fixtures` gives the same files).
- Bookmarklet check (`scripts/screenshots/bookmarklet-check.ts`): a local page with
  `Content-Security-Policy: default-src 'none'; script-src 'none'` (its own inline
  script is blocked), the link read from `/capture`, run outside the page's CSP;
  the popup opens `/save` with the right `url`, `title` (with quotes, accents and an
  emoji) and `description`, saves, and closes itself. Chromium, Firefox and WebKit
  pass. Playwright cannot click a bookmarks bar, so the browsers' own rule that a
  bookmark's `javascript:` runs outside the page's CSP is not tested here; the
  owner's first real use in Safari and Chrome confirms it.
- Screenshots: [DIFF.md](/docs/rust-agent/screenshots/DIFF.md#ticket-04--capture-pages-and-admin-cards-2026-12-06).

## Decisions

- `/save` sends `Referrer-Policy: same-origin`, not `no-referrer`: with
  `no-referrer`, browsers send `Origin: null` on the page's own form POST, which
  the Origin check must refuse (found by the screenshot run).
- A GET with a title asks the AI provider for a suggestion (a read, not a write);
  without a title nothing is fetched, and the save reads the page and picks.
- With no AI suggestion, `other` is preselected (as the note says); "Pick for me"
  lets the save choose again.
- The bookmarklet does not cut the URL (a cut URL is a wrong URL); `/save` explains
  a too-long one. Title and description are cut to 500 / 1000 UTF-16 units.
- An already saved URL shows its stored values, not the page's new ones; an empty
  description on Update keeps the stored one (the tool cannot clear it).

## Ready-made Shortcut (2026-12-06)

The owner found the manual build too hard. `scripts/shortcut/build.py` now writes the Shortcut
(import questions: site address, default https://bookmarks.mobayilo.com, and a write token) and
`scripts/shortcut/build.sh` signs it with `shortcuts sign --mode anyone`. The Worker serves it at
`/shortcut/save-to-bookmarks.shortcut`; `/capture` shows "Add the Shortcut" above the manual steps.

Owner test 2026-12-06: the first two builds returned no link (the "Get URLs from Input" action needs the Shortcut Input as a text token, not an attachment); the third build saves from Safari and from X. The "↑ Error" next to the file in Files is only iCloud Drive failing to upload the download; tapping the file still imports it.

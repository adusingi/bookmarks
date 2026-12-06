---
type: Ticket
title: "04 — Capture: bookmarklet, /save page, iOS Shortcut"
description: Replace Telegram capture with a desktop bookmarklet and save page (same-origin POST + CSRF) and an iOS share-sheet Shortcut that uses a personal token.
ticket_type: feature
status: todo
blocked_by: [05, 06]
branch: feat/capture
timestamp: 2026-12-06T10:36:31+09:00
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

- [ ] Bookmarklet works in Chrome, Safari and Firefox on a page with a strict CSP (it opens a window; it does not inject script)
- [ ] CSRF test: a cross-site POST to `/save` fails; a GET to `/save` never writes
- [ ] Owner confirms the Shortcut saves from the Safari and X share sheets
- [ ] No Telegram code or env var is left (`git grep -i telegram` only in history docs)

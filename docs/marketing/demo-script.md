---
type: Video Script
title: Demo script (45 seconds)
description: A short screen-recorded demo of saving a link with the bookmarklet and asking Claude to find and save bookmarks over MCP.
tags: [marketing, demo, video]
timestamp: 2026-12-06T15:11:58+09:00
---

# Demo script (45 seconds)

Record at 1440 × 900, `mobayilo` theme, browser zoom 100 %, no notifications. Use
the production board after the cutover, with Claude (claude.ai) already connected
from `/agents`. Captions only, no voice; captions in quotes.

| Time | Screen | Caption |
|---|---|---|
| 0–5 s | An article in the browser (for example the Cloudflare D1 docs). | "I save links while I read." |
| 5–12 s | Click the bookmarklet. The small window shows title, description and the suggested category. Press **Save**; it closes. | "One click. The AI picks the category." |
| 12–17 s | Switch to the board `/`; the new link is at the top. | "It is on my board." |
| 17–30 s | Claude: type "What did I save about D1 this month?" Claude calls `search_bookmarks` and lists the link with its date. | "Weeks later, I ask Claude." |
| 30–40 s | Claude: "Save https://… under Japan." It calls `save_bookmark` (first time: the OAuth consent page, press **Allow**). Reload the board: the link is there under Japan. | "It can save for me too — only with my permission." |
| 40–45 s | `/agents` page, scroll past the client list. | "Claude, ChatGPT, Cursor, VS Code, the CLI. Open source: bookmarks.mobayilo.com/agents" |

Notes: show the OAuth consent once, it answers the obvious trust question. Do not
show `/admin/tokens` with a real token on screen.

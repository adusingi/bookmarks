---
type: Asset List
title: Screenshots to use
description: Which screenshot to use where in the launch, with its path; how to shoot them again from the production site.
tags: [marketing, screenshots]
timestamp: 2026-12-06T16:13:31+09:00
---

# Screenshots to use

The launch shots of `/agents` and the board are lossless WebP in
[`docs/marketing/launch/`](/docs/marketing/launch/), shot from production
(https://bookmarks.mobayilo.com, real data) on 2026-12-06. The capture and save shots
(ticket 04) are in [`docs/rust-agent/screenshots/after/`](/docs/rust-agent/screenshots/after/)
(`wrangler dev`, fixture data). To shoot the launch set again:

```bash
pnpm screenshots:agents https://bookmarks.mobayilo.com docs/marketing/launch
dwebp docs/marketing/launch/agents-mobayilo-1440.webp -o agents.png   # X and LinkedIn want PNG or JPEG
```

| Use | File | Why |
|---|---|---|
| X/Bluesky post 1, LinkedIn, Show HN preview | `agents-mobayilo-1440.webp` | the page title and the tool list in the default (dark) theme |
| X/Bluesky post 2 | `agents-full-solarized-light-1440.webp`, cropped to "What your AI can do" | the 10 tools, public and owner, in a light theme |
| X/Bluesky post 3, LinkedIn second image | `board-footer-mobayilo-1440.webp` or `board-footer-solarized-light-1440.webp` | the board itself |
| Mobile story (Bluesky, LinkedIn mobile) | `agents-mobayilo-375.webp` | the page on a phone |
| Save flow | `save-prefilled-mobayilo-560.webp`, `save-done-mobayilo-560.webp` (ticket 04) | the bookmarklet window |
| Capture setup | `capture-mobayilo-1440.webp` (ticket 04) | bookmarklet and Shortcut steps |

Do not use shots that show a real token (`tokens-*` with a new token) or the admin
with private links.

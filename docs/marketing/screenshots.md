---
type: Asset List
title: Screenshots to use
description: Which screenshot to use where in the launch, with its path; how to shoot them again from the production site.
tags: [marketing, screenshots]
timestamp: 2026-12-06T15:11:58+09:00
---

# Screenshots to use

The files are lossless WebP in
[`docs/rust-agent/screenshots/after/`](/docs/rust-agent/screenshots/after/), shot on
`wrangler dev` with the fixture data (`localhost` URLs on the page). Before posting,
shoot them again from production so the page shows `bookmarks.mobayilo.com`:

```bash
pnpm screenshots:agents https://bookmarks.mobayilo.com /tmp/launch-shots
dwebp /tmp/launch-shots/agents-mobayilo-1440.webp -o agents.png   # X and LinkedIn want PNG or JPEG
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

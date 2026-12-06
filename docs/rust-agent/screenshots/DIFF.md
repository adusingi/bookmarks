---
type: Research
title: "Ticket 03 — screenshot diff: Next.js (before) vs Worker (after)"
description: Pixel diff of 125 screenshot pairs of the board and the admin, every theme at 1440, 768 and 375 px, with the reason for every non-zero difference; plus Lighthouse and bundle size.
timestamp: 2026-12-06T14:30:00+09:00
---

# Ticket 03 — screenshot diff

Part of [ticket 03](/docs/rust-agent/tickets/03-ui.md).

## How it was made

- Same data on both sides: [`scripts/screenshots/seed.sql`](/scripts/screenshots/seed.sql)
  (20 links, 11 populated categories) in a scratch Postgres 18
  ([`pg.sh`](/scripts/screenshots/pg.sh)) for Next.js 16 (`next build` +
  `next start`), and the same rows moved to local D1 with `pg-to-d1` for the
  Worker (`wrangler dev`, 4.171).
- [`capture.ts`](/scripts/screenshots/capture.ts) (Playwright 1.65,
  Chromium, DPR 1, `Asia/Tokyo`): 10 themes × 1440/768/375 px; board,
  filter "AI & ML", the closed mobile menu (768/375), admin; plus full-page
  board and admin, "+N more", the theme panel and the location picker for
  the default theme. Weather and location APIs are mocked; the clock shows
  09:41. Admin sign-in: Next.js `ADMIN_PASSWORD`; Worker the real `/login`
  password form (ticket 05).
- [`diff.ts`](/scripts/screenshots/diff.ts): pixelmatch, threshold 0.1.
- Images: lossless WebP (`cwebp -lossless -z 9`, pixel-exact, about a
  third of the PNG size) in [`before/`](before/) and [`after/`](after/).
  `capture.ts` shoots PNG to a temp folder and converts; `diff.ts` decodes
  with `dwebp`. The "before" set was shot as PNG and converted the same way.
- `after/` also has pages with no "before": `login-*`, `consent-*`,
  `tokens-*` and `tokens-full-*` (default and solarized-light themes; the
  tokens page with one new token and connected OAuth apps). Below 900 px
  the token and app tables become stacked cards ("label  value" lines and
  the Revoke button); a scripted check found no clipped content on
  `/admin/tokens`, the consent page or `/login` at 1440, 768 and 375 px in
  any theme.

## Result

**Board, filters, mobile menu, "+N more", theme panel, location picker:
identical** except for the cases below. 29 pairs are 0 px; the rest are
explained:

1. **Board and filter shots, 4–18 px at 1440 and 768 px** (none at 375,
   where the badge wraps): sub-pixel anti-aliasing of a few glyphs in the
   weather badge row. Checked at 4× zoom: same glyphs, same positions.
2. **Filter shots in the 9 non-default themes, 250–470 px**: a bug of the
   old app, fixed. The footer button kept the server-rendered label
   "mobayilo" after hydration (`suppressHydrationWarning`) while the page
   used the stored theme; the Worker's script shows the stored theme's name
   ("nord"…). The pixels are that label.
3. **Admin, 0.01–0.4 % at 1440/768 and 2–9 % at 375 px**: new on purpose.
   The header has an "Agent access" link to `/admin/tokens` (ticket 06,
   asked by the CTO). At 375 px the heading wraps to two lines, so the page
   below moves down 8 px (the full-page 375 shot is 8 px taller).

Old-app bug found on the way (not in the table, the capture works around
it): Next.js rendered the weather badge's clock on the server; when the
browser's minute or time zone differed, React's hydration error re-rendered
`<html>` and reset `data-theme` to the default. Readers outside the
server's time zone lost their theme on every load. The Worker has no
hydration, so the theme always sticks.

## Lighthouse (accessibility, `/`, mobile, Lighthouse latest)

| | Score | Failing audits |
|---|---:|---|
| Before (Next.js) | 95 | `link-name` (footer icon links have no name on phones) |
| After (Worker) | **100** | — |

## Bundle (Vite 8, no warnings)

| File | Size | gzip |
|---|---:|---:|
| `assets/app.js` | 21.8 kB | **7.3 kB** |
| `assets/app.css` (Tailwind + board + themes + auth/tokens) | 39 kB | 7.6 kB |


## All pairs

| Screenshot | Size | Different pixels | % |
|---|---|---:|---:|
| admin-catppuccin-1440.webp | 1440×900 | 469 | 0.036 % |
| admin-catppuccin-375.webp | 375×812 | 27748 | 9.113 % |
| admin-catppuccin-768.webp | 768×1024 | 3320 | 0.422 % |
| admin-catppuccin-latte-1440.webp | 1440×900 | 451 | 0.035 % |
| admin-catppuccin-latte-375.webp | 375×812 | 20923 | 6.871 % |
| admin-catppuccin-latte-768.webp | 768×1024 | 484 | 0.062 % |
| admin-full-mobayilo-1440.webp | 1440×2570 | 548 | 0.015 % |
| admin-full-mobayilo-375.webp | 615×2570 vs 615×2578 | — | size differs |
| admin-full-mobayilo-768.webp | 768×2570 | 550 | 0.028 % |
| admin-gruvbox-1440.webp | 1440×900 | 471 | 0.036 % |
| admin-gruvbox-375.webp | 375×812 | 23382 | 7.679 % |
| admin-gruvbox-768.webp | 768×1024 | 605 | 0.077 % |
| admin-mobayilo-1440.webp | 1440×900 | 548 | 0.042 % |
| admin-mobayilo-375.webp | 375×812 | 7999 | 2.627 % |
| admin-mobayilo-768.webp | 768×1024 | 550 | 0.070 % |
| admin-nord-1440.webp | 1440×900 | 172 | 0.013 % |
| admin-nord-375.webp | 375×812 | 7386 | 2.426 % |
| admin-nord-768.webp | 768×1024 | 237 | 0.030 % |
| admin-osaka-jade-1440.webp | 1440×900 | 457 | 0.035 % |
| admin-osaka-jade-375.webp | 375×812 | 18937 | 6.219 % |
| admin-osaka-jade-768.webp | 768×1024 | 531 | 0.068 % |
| admin-rose-pine-dawn-1440.webp | 1440×900 | 449 | 0.035 % |
| admin-rose-pine-dawn-375.webp | 375×812 | 18909 | 6.210 % |
| admin-rose-pine-dawn-768.webp | 768×1024 | 273 | 0.035 % |
| admin-solarized-light-1440.webp | 1440×900 | 468 | 0.036 % |
| admin-solarized-light-375.webp | 375×812 | 20898 | 6.863 % |
| admin-solarized-light-768.webp | 768×1024 | 507 | 0.064 % |
| admin-tokyo-night-1440.webp | 1440×900 | 470 | 0.036 % |
| admin-tokyo-night-375.webp | 375×812 | 20082 | 6.595 % |
| admin-tokyo-night-768.webp | 768×1024 | 551 | 0.070 % |
| admin-vesper-1440.webp | 1440×900 | 464 | 0.036 % |
| admin-vesper-375.webp | 375×812 | 19870 | 6.525 % |
| admin-vesper-768.webp | 768×1024 | 211 | 0.027 % |
| board-catppuccin-1440.webp | 1440×900 | 17 | 0.001 % |
| board-catppuccin-375.webp | 375×812 | 0 | 0.000 % |
| board-catppuccin-768.webp | 768×1024 | 17 | 0.002 % |
| board-catppuccin-latte-1440.webp | 1440×900 | 4 | 0.000 % |
| board-catppuccin-latte-375.webp | 375×812 | 0 | 0.000 % |
| board-catppuccin-latte-768.webp | 768×1024 | 12 | 0.002 % |
| board-full-mobayilo-1440.webp | 1440×1465 | 9 | 0.000 % |
| board-full-mobayilo-375.webp | 375×1851 | 0 | 0.000 % |
| board-full-mobayilo-768.webp | 768×1613 | 12 | 0.001 % |
| board-gruvbox-1440.webp | 1440×900 | 17 | 0.001 % |
| board-gruvbox-375.webp | 375×812 | 0 | 0.000 % |
| board-gruvbox-768.webp | 768×1024 | 18 | 0.002 % |
| board-mobayilo-1440.webp | 1440×900 | 9 | 0.001 % |
| board-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| board-mobayilo-768.webp | 768×1024 | 12 | 0.002 % |
| board-nord-1440.webp | 1440×900 | 8 | 0.001 % |
| board-nord-375.webp | 375×812 | 0 | 0.000 % |
| board-nord-768.webp | 768×1024 | 16 | 0.002 % |
| board-osaka-jade-1440.webp | 1440×900 | 14 | 0.001 % |
| board-osaka-jade-375.webp | 375×812 | 0 | 0.000 % |
| board-osaka-jade-768.webp | 768×1024 | 15 | 0.002 % |
| board-rose-pine-dawn-1440.webp | 1440×900 | 4 | 0.000 % |
| board-rose-pine-dawn-375.webp | 375×812 | 0 | 0.000 % |
| board-rose-pine-dawn-768.webp | 768×1024 | 10 | 0.001 % |
| board-solarized-light-1440.webp | 1440×900 | 15 | 0.001 % |
| board-solarized-light-375.webp | 375×812 | 0 | 0.000 % |
| board-solarized-light-768.webp | 768×1024 | 15 | 0.002 % |
| board-tokyo-night-1440.webp | 1440×900 | 14 | 0.001 % |
| board-tokyo-night-375.webp | 375×812 | 0 | 0.000 % |
| board-tokyo-night-768.webp | 768×1024 | 15 | 0.002 % |
| board-vesper-1440.webp | 1440×900 | 14 | 0.001 % |
| board-vesper-375.webp | 375×812 | 0 | 0.000 % |
| board-vesper-768.webp | 768×1024 | 15 | 0.002 % |
| filtered-catppuccin-1440.webp | 1440×900 | 409 | 0.032 % |
| filtered-catppuccin-375.webp | 375×812 | 393 | 0.129 % |
| filtered-catppuccin-768.webp | 768×1024 | 395 | 0.050 % |
| filtered-catppuccin-latte-1440.webp | 1440×900 | 403 | 0.031 % |
| filtered-catppuccin-latte-375.webp | 375×812 | 385 | 0.126 % |
| filtered-catppuccin-latte-768.webp | 768×1024 | 396 | 0.050 % |
| filtered-gruvbox-1440.webp | 1440×900 | 411 | 0.032 % |
| filtered-gruvbox-375.webp | 375×812 | 397 | 0.130 % |
| filtered-gruvbox-768.webp | 768×1024 | 415 | 0.053 % |
| filtered-mobayilo-1440.webp | 1440×900 | 14 | 0.001 % |
| filtered-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| filtered-mobayilo-768.webp | 768×1024 | 7 | 0.001 % |
| filtered-nord-1440.webp | 1440×900 | 263 | 0.020 % |
| filtered-nord-375.webp | 375×812 | 265 | 0.087 % |
| filtered-nord-768.webp | 768×1024 | 250 | 0.032 % |
| filtered-osaka-jade-1440.webp | 1440×900 | 343 | 0.026 % |
| filtered-osaka-jade-375.webp | 375×812 | 331 | 0.109 % |
| filtered-osaka-jade-768.webp | 768×1024 | 349 | 0.044 % |
| filtered-rose-pine-dawn-1440.webp | 1440×900 | 399 | 0.031 % |
| filtered-rose-pine-dawn-375.webp | 375×812 | 382 | 0.125 % |
| filtered-rose-pine-dawn-768.webp | 768×1024 | 386 | 0.049 % |
| filtered-solarized-light-1440.webp | 1440×900 | 451 | 0.035 % |
| filtered-solarized-light-375.webp | 375×812 | 427 | 0.140 % |
| filtered-solarized-light-768.webp | 768×1024 | 436 | 0.055 % |
| filtered-tokyo-night-1440.webp | 1440×900 | 467 | 0.036 % |
| filtered-tokyo-night-375.webp | 375×812 | 446 | 0.146 % |
| filtered-tokyo-night-768.webp | 768×1024 | 457 | 0.058 % |
| filtered-vesper-1440.webp | 1440×900 | 452 | 0.035 % |
| filtered-vesper-375.webp | 375×812 | 443 | 0.145 % |
| filtered-vesper-768.webp | 768×1024 | 471 | 0.060 % |
| filters-more-mobayilo-1440.webp | 1440×900 | 9 | 0.001 % |
| filters-more-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| filters-more-mobayilo-768.webp | 768×1024 | 12 | 0.002 % |
| location-picker-mobayilo-1440.webp | 1440×900 | 0 | 0.000 % |
| location-picker-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| location-picker-mobayilo-768.webp | 768×1024 | 0 | 0.000 % |
| menu-closed-catppuccin-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-catppuccin-768.webp | 768×1024 | 17 | 0.002 % |
| menu-closed-catppuccin-latte-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-catppuccin-latte-768.webp | 768×1024 | 8 | 0.001 % |
| menu-closed-gruvbox-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-gruvbox-768.webp | 768×1024 | 17 | 0.002 % |
| menu-closed-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-mobayilo-768.webp | 768×1024 | 15 | 0.002 % |
| menu-closed-nord-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-nord-768.webp | 768×1024 | 10 | 0.001 % |
| menu-closed-osaka-jade-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-osaka-jade-768.webp | 768×1024 | 14 | 0.002 % |
| menu-closed-rose-pine-dawn-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-rose-pine-dawn-768.webp | 768×1024 | 4 | 0.001 % |
| menu-closed-solarized-light-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-solarized-light-768.webp | 768×1024 | 14 | 0.002 % |
| menu-closed-tokyo-night-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-tokyo-night-768.webp | 768×1024 | 15 | 0.002 % |
| menu-closed-vesper-375.webp | 375×812 | 0 | 0.000 % |
| menu-closed-vesper-768.webp | 768×1024 | 14 | 0.002 % |
| theme-panel-mobayilo-1440.webp | 1440×900 | 0 | 0.000 % |
| theme-panel-mobayilo-375.webp | 375×812 | 0 | 0.000 % |
| theme-panel-mobayilo-768.webp | 768×1024 | 0 | 0.000 % |

125 pairs, 96 with a difference.

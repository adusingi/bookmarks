# Log

- 2026-12-06 — Bundle created from the CTO brief and the owner's answers: Cloudflare only (Rust Worker + D1), askama UI without React or browser WASM, magic-link auth, one owner per install with public reads, Telegram replaced by a bookmarklet and an iOS Shortcut, domain bookmarks.mobayilo.com with a 301 from news.infiniwa.com. Tickets 00–10.
- 2026-12-06 — Ticket 00 done on `chore/rename-bookmark`: display name "Bookmarks", repo `adusingi/bookmarks`, technical name `bookmark`; admin cookie renamed (owner logs in once again); compose/db names kept for ticket 08.
- 2026-12-06 — Owner decision: `bookmarks` (plural) for all technical identifiers too (package, cookies, storage keys, crates `bookmarks-*`, CLI, D1, folder). Applied on `chore/bookmarks-naming`; ticket 01 renames its crate to `bookmarks-core`.
- 2026-12-06 — Ticket 01 done on `feat/bookmark-core`: golden fixtures from the TS code (`pnpm fixtures`) and the pure `bookmarks-core` crate (wasm32) matching them; slugs and OKF render byte-identical; intended differences (http(s)-only URLs, head-only metadata, host-based enrichment) documented in the crate README.
- 2026-12-06 — GitHub issues #1–#11 (one per ticket) and tracking issue #12 created at the owner's request; #1 and #2 closed as done.

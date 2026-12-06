---
type: Ticket
title: "01 — Golden fixtures + bookmarks-core crate"
description: Capture today's TS behaviour (slugs, OKF concept and render, metadata parse, category reply parse) as golden fixtures, then build the pure Rust core to match it.
ticket_type: feature
status: done
blocked_by: []
branch: feat/bookmark-core
timestamp: 2026-12-06T10:41:09+09:00
---

# 01 — Golden fixtures + bookmarks-core crate

Part of [the map](/docs/rust-agent/map.md).

## Scope

1. **Golden fixtures** (`fixtures/*.json`) from a script (`scripts/gen-fixtures.ts`, tsx)
   that calls the current TS code:
   - `slugify` and `conceptSlug` (`lib/okf/slug.ts`): ASCII, accents (NFKD), CJK, emoji,
     empty title, 60-char cut with a trailing dash, very long titles, URLs with query and fragment.
   - `buildOkfConcept` / `OkfConceptSchema` (`lib/okf/concept.ts`): valid and invalid inputs
     (bad URL, empty title, title 501 chars, description 1001 chars) with the error field.
   - OKF render (`lib/okf/render.ts`): link concept, category index, root index — byte-identical text.
   - Metadata parse: move the HTML part of `scrapeOg` (`agent/parser.ts`) into a pure function
     first (`html → { title, description }` + the `domain()` fallback); fixtures from saved HTML.
   - `extractSlug` (AI reply → slug or `other`) and `truncateDescription`.
   - The social / YouTube URL regexes (which URL takes which enrichment path).
   - The WMO weather-code table (`app/api/weather/route.ts`).
2. **Cargo workspace** at the repo root; crate `crates/bookmarks-core` (no I/O, no async):
   types `Bookmark`, `Category`, `OkfConcept`, `NewBookmark`, `BookmarkPatch`, `CategoryInput`
   with serde + schemars; validation with clear error codes; the functions above.
   Metadata parse must be bounded (max bytes in, stop after `</head>`) and build for wasm32.
3. Tests: one test per fixture file, unit tests, and `proptest` for slug properties
   (stable, ≤ 68 chars, only `[a-z0-9-]`).

## Rules

- Where Rust and TS differ (for example Unicode normalisation), do not copy a bug blindly.
  A slug difference breaks D6, so slugs must match for every row in production; any other
  difference goes in the crate README with the decision.
- Only the pure-function move in `agent/parser.ts` may change TS code.

## Done when

- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (native and wasm32), `cargo test` green
- [x] `pnpm lint` and `pnpm build` still green
- [x] Every fixture passes, or the difference is documented with a reason
- [x] Crate README: public API, limits, error codes, differences table; JSON Schema snapshots in `crates/bookmarks-core/schemas/`

## Outcome

- **Fixtures:** `pnpm fixtures` (`scripts/gen-fixtures.ts`, inputs in `scripts/fixtures/cases.ts`)
  writes `fixtures/{slugs,concepts,render,metadata,category-reply,enrichment,weather}.json`
  from the TS code; 21 hand-written pages in `fixtures/html/`. The WMO table is read from
  the route source (a Next route file cannot export it).
- **TS change:** `parseHtmlMetadata(html, url)` is a pure export of `agent/parser.ts` and
  `scrapeOg` calls it; `extractSlug`, `domain`, `truncateDescription` and the two URL
  regexes are now exported (no behaviour change).
- **Crate:** `crates/bookmarks-core` (workspace at the repo root, edition 2024). Slugs
  (34 slugify + 68 conceptSlug rows), concepts, render (byte-identical, incl. the new
  "Bookmarks" heading), category reply, truncation and weather all match TS exactly.
  Metadata parse uses `lol_html` (streaming, stops at `</head>`/`<body>`, 512 KiB cap) +
  `htmlize` for entities.
- **Intended differences** (named in the tests and the crate README): http(s)-only URLs
  (3 concept rows); `<head>`-only metadata (2 pages); host-based enrichment path (6 URLs);
  CTO review: text cuts never split a surrogate pair (1 render row, 2 truncate rows).
- **Not measured yet:** metadata-parse CPU time in the Worker (ticket 02).

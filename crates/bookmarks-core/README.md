# bookmarks-core

The pure domain logic of Bookmarks: URL rules, slugs, OKF concepts and render,
page-metadata parse, AI category-reply parse, input limits and the WMO
weather table. No I/O, no async, no network and no clock. The same code runs
natively (tests, the CLI) and in `wasm32-unknown-unknown` (the Worker).

- Behaviour is pinned to the old TypeScript code by golden fixtures in
  [`/fixtures`](../../fixtures). `pnpm fixtures` (`scripts/gen-fixtures.ts`)
  runs the TS code and writes them; the tests in `tests/fixtures_*.rs` read
  them. Every intended difference is a named row in a test (`KNOWN_DIFFS`)
  and in the table below.
- Every public record and input type implements `serde` and
  `schemars::JsonSchema`. Snapshots are in [`schemas/`](schemas/);
  regenerate with `UPDATE_SCHEMAS=1 cargo test -p bookmarks-core --test schema`.
- `#![forbid(unsafe_code)]` (workspace lint), no `unwrap`/`expect` in library code.

## Public API

```rust
// Slugs (byte-identical to lib/okf/slug.ts, decision D6)
pub fn slugify(value: &str) -> String;                  // <= 60 chars of [a-z0-9-]
pub fn concept_slug(title: &str, url: &str) -> String;  // "<slug|link>-<sha256(url)[..7]>"

// OKF concept (lib/okf/concept.ts)
pub struct BuildConceptInput { url, title, description: Option, category_slug, tags: Option<Vec> }
pub struct OkfConcept { kind: ConceptKind::Link, title, description, resource, category_slug, tags, slug, timestamp }
pub fn build_okf_concept(input: &BuildConceptInput) -> Result<OkfConcept, Error>;
impl OkfConcept { pub fn validate(&self) -> Result<(), Error>; }
pub fn validate_title(&str) -> Result<(), Error>;
pub fn validate_description(&str) -> Result<(), Error>;

// OKF render (lib/okf/render.ts), byte-identical text (one documented exception)
pub fn render_link_concept(link: &RenderLink) -> String;
pub fn render_category_index(category: &RenderCategory, links: &[RenderLink]) -> String;
pub fn render_root_index(source_label: &str, generated_at: &str,
                         populated: &[PopulatedCategory], total_links: usize) -> String;
pub fn link_file_name(link: &RenderLink) -> String;

// URL rules
pub fn validate_url(field: &'static str, url: &str) -> Result<(), Error>;
pub fn domain(url: &str) -> String;                     // host without "www."
pub fn enrichment_path(url: &str) -> EnrichmentPath;    // Youtube | Social | Web

// Page metadata (parseHtmlMetadata in agent/parser.ts)
pub fn parse_html_metadata(html: &str, url: &str) -> PageMetadata; // { title, description }

// AI reply and description cut (agent/parser.ts)
pub fn extract_category_slug<S: AsRef<str>>(raw: &str, slugs: &[S]) -> String; // or "other"
pub fn truncate_description(description: Option<&str>) -> Option<String>;

// Weather badge (app/api/weather/route.ts)
pub fn decode_wmo(code: i64) -> WeatherLabel;           // { label, icon }

// Records and inputs (camelCase JSON, same as today's GET API)
pub struct Bookmark { id, url, title, description, kind /* "type" */, tags, slug, created_at, category: CategoryRef }
pub struct Category { id, name, slug, seeded, created_at }
pub struct NewBookmark { url, title: Option, description: Option, category_slug: Option } // + validate()
pub struct BookmarkPatch { title: Option, description: Option<Option>, category_slug: Option } // + validate()
pub struct CategoryInput { name, slug }                 // + validate()
pub fn validate_category_slug(field: &'static str, slug: &str) -> Result<(), Error>;

// Search fold (D1 search, ticket 02): NFKC, then Unicode lower case
pub fn search_fold(text: &str) -> String;

// created_at text (D1 stores one canonical form, ticket 02)
pub fn parse_micros(text: &str) -> Result<i64, Error>;   // RFC 3339 or Postgres text → µs since epoch
pub fn format_micros(micros: i64) -> String;             // "YYYY-MM-DDTHH:MM:SS.ffffffZ"
pub fn normalize_timestamp(text: &str) -> Result<String, Error>; // parse + format
pub fn to_js_iso(text: &str) -> String;                  // JS Date#toISOString(): ms, cut not rounded

// JS string semantics, public for the Worker: bookmarks_core::js::{utf16_len, js_trim, json_quote, ...}
// Limits: bookmarks_core::limits::*
```

## Limits

| Constant | Value | Unit |
|---|---|---|
| `MAX_TITLE_LEN` | 500 | UTF-16 code units (as zod counted) |
| `MAX_DESCRIPTION_LEN` | 1000 | UTF-16 code units |
| `MAX_CATEGORY_NAME_LEN` | 100 | UTF-16 code units |
| `MAX_CATEGORY_SLUG_LEN` | 50 | ASCII characters, `^[a-z0-9-]+$` |
| `MAX_URL_BYTES` | 8192 | UTF-8 bytes (new; TS had no limit) |
| `MAX_SLUG_BASE_LEN` / `MAX_CONCEPT_SLUG_LEN` | 60 / 68 | ASCII characters |
| `MAX_HTML_BYTES` | 512 KiB | bytes of HTML read by `parse_html_metadata` |

The JSON Schemas give `minLength`/`maxLength`, which JSON Schema counts in
code points. They are a hint for clients; `validate()` is the rule.

## Error codes

One enum, `Error`. `code()` is a stable snake_case string; `field()` is the
camelCase JSON path of the input (the same path zod gave).

| Code | Field | Meaning |
|---|---|---|
| `invalid_url` | `url` / `resource` | Not an absolute WHATWG URL, or an http(s) URL without a host |
| `unsupported_url_scheme` | `url` / `resource` | Parses, but the scheme is not `http` or `https` |
| `url_too_long` | `url` / `resource` | Over `MAX_URL_BYTES` |
| `title_empty` | `title` | Empty |
| `title_too_long` | `title` | Over `MAX_TITLE_LEN` |
| `description_too_long` | `description` | Over `MAX_DESCRIPTION_LEN` |
| `category_slug_empty` | `categorySlug` / `slug` | Empty |
| `category_slug_too_long` | `categorySlug` / `slug` | Over `MAX_CATEGORY_SLUG_LEN` |
| `invalid_category_slug` | `categorySlug` / `slug` | Characters outside `[a-z0-9-]` |
| `category_name_empty` | `name` | Empty |
| `category_name_too_long` | `name` | Over `MAX_CATEGORY_NAME_LEN` |
| `tag_empty` | `tags.N` | Tag N is empty |
| `invalid_timestamp` | `createdAt` | Not RFC 3339 / Postgres timestamp text, or sub-microsecond digits that are not zero |

Validation returns the first error, in zod's field order (title, description,
resource, categorySlug, tags).

## HTML parser: `lol_html`

`parse_html_metadata` uses [`lol_html`](https://docs.rs/lol_html), Cloudflare's
streaming HTML rewriter (the engine behind the Workers `HTMLRewriter`).

- **CPU budget.** It is a streaming tokenizer, not a tree builder: no DOM is
  allocated. The scan stops at `</head>` or `<body>` (a handler error is the
  stop signal), and the input is cut to `MAX_HTML_BYTES` first, so the cost is
  bounded by the `<head>`, not the page. Ticket 02 measures it in the Worker.
- **Correct tokenizing.** It follows the HTML tokenizer states: `<script>`,
  `<style>`, comments and `<noscript>` contents are not read as tags, which
  matches cheerio (parse5) on every fixture.
- **wasm32.** Pure Rust; builds for `wasm32-unknown-unknown`.
- `tl` was the alternative: faster on whole documents, but it builds a full
  node list (no early stop) and is less exact on script/raw-text content.

`lol_html` gives raw text and attribute values, so the crate decodes entities
with `htmlize` (the full HTML5 entity table, attribute rules for `&amp` without
`;`, Windows-1252 numeric references) after CR LF to LF normalisation, as the
HTML parser does.

## Differences from the TypeScript code

All slug, concept (valid inputs), render and category-reply fixtures match
byte for byte, except the rows named below. These are the intended differences:

| Area | TypeScript | Rust | Why |
|---|---|---|---|
| URL scheme (concept, inputs) | Any URL `new URL()` parses (`mailto:`, `javascript:`, `ftp:`) | Only `http`/`https`; else `unsupported_url_scheme` | A `javascript:` link on the board is an XSS risk. Production rows all came from the Telegram bot, which always builds `http(s)://` URLs, so D6 is safe. |
| URL length | No limit | `MAX_URL_BYTES` (8192) | Bounds input; far above real URLs. |
| Metadata: `<title>` | cheerio `.text()` joins **every** `<title>`, so SVG icon titles in `<body>` are appended ("Icon gallerySearch iconMenu icon") | Only `<title>` elements before `</head>`/`<body>` | The TS output was a bug; fixture `svg-titles-in-body.html`. |
| Metadata: meta tags in `<body>` | Found | Ignored (the scan stops at `<body>`) | Bounded CPU; fixture `meta-in-body.html`. A meta between `</head>` and `<body>` (which parse5 moves back into the head) is also ignored. |
| Enrichment path | Regexes anywhere in the string: `netflix.com` and `dropbox.com` (contain "x.com"), `notyoutube.com`, `?ref=youtube.com` count as social/YouTube; `YOUTUBE.com` and `watch?feature=x&v=id` are not YouTube | Host (or subdomain) match on the parsed URL; YouTube = `/watch?v=<id>` (any query position), `/shorts/<id>`, `youtu.be/<id>` | The regex was wrong for real hosts. Only affects which metadata API is tried first; the page fallback is unchanged. 6 rows in `enrichment.json`. |
| Category reply: JSON nesting | `JSON.parse` has no depth limit | serde_json limit (128 levels) → `other` | Not a real AI reply shape. |
| Cutting text at a surrogate pair (OKF one-line description at 159 UTF-16 units, `truncate_description` at 997) | TS splits surrogate pairs (invalid YAML / U+FFFD): the OKF description gets a lone `\udXXX` escape, `truncate_description` a U+FFFD | Rust cuts at a char boundary: same UTF-16 budget, the partial character is dropped | Valid UTF-8 and YAML, no U+FFFD. 1 render row (`description_cut_splits_emoji`), 2 truncate rows. |
| Unicode tables | V8 `toLowerCase` + ICU NFKD | Rust std `to_lowercase` + `unicode-normalization` | Same on every fixture (accents, ligatures, fullwidth, `İ`, `ǅ`, `K`, `ℌ`, CJK, emoji). Could only drift for characters assigned in a future Unicode version. |

Kept on purpose (parity, not bugs worth a slug or data change): a title of
only spaces is valid (zod `min(1)` did not trim), and `oneLine` cuts at 159
UTF-16 units plus `…`.

## Search (decision for D1, ticket 02)

D1 is SQLite without ICU: `lower()` and `LIKE` fold ASCII only, so
`café` would not find `CAFÉ`. FTS5 was the other option, but its `unicode61`
tokenizer cannot find a word inside Japanese text (no spaces), the
`trigram` tokenizer needs at least 3 characters (a 1- or 2-kanji query like
`東京` finds nothing), and `wrangler d1 export` cannot export virtual tables.

So the Worker stores `title_fold` and `description_fold` (`search_fold`:
NFKC, then Unicode lower case) next to each row, folds the query the same
way, and matches with `instr(fold, ?) > 0`. Tested with Japanese (1 and 2
kanji, katakana), accents in both cases, `ü`, full-width letters, and `%`/`_`
(`crates/bookmarks-worker/tests/api.rs`, and the legacy snapshot cases).
A bookmark list is small (one owner), so a scan is fine; revisit with FTS if
it reaches tens of thousands of rows.

Differences from Postgres `ILIKE`: `%` and `_` in the query are plain
characters (ILIKE treated them as wildcards); NFKC makes full-width letters
match ASCII. `ß` vs `ss` does not match in either.

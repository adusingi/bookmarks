# bookmarks-tools

The tool registry of Bookmarks (map decision D7): every capability an agent
or a client gets is one tool, defined once, with a name, an agent-facing
description, a `schemars` input and output schema, a scope (`public` or
`write`), MCP-style effect hints and a REST binding. The REST API
(`/api/v1`, ticket 02), MCP, UTCP, the A2A card and `llms.txt` (ticket 07)
and the CLI (ticket 10) are views of
this one list. No Worker or HTTP types: plain Rust, tested natively.

| Tool | Scope | REST | Input → output |
|---|---|---|---|
| `list_bookmarks` | public | `GET /api/v1/bookmarks?category=&limit=&offset=` | `ListBookmarksInput` → `BookmarkPage` |
| `search_bookmarks` | public | `GET /api/v1/search?q=&category=&limit=&offset=` | `SearchBookmarksInput` → `BookmarkPage` |
| `get_bookmark` | public | `GET /api/v1/bookmarks/{id}` (`{id}` is an id or a slug) | `GetBookmarkInput` → `Bookmark` |
| `list_categories` | public | `GET /api/v1/categories` | `NoInput` → `CategoryList` (with counts) |
| `export_okf` | public | `GET /api/v1/export/okf` (zip) | `NoInput` → `OkfBundle` |
| `save_bookmark` | write | `POST /api/v1/bookmarks` (201 new, 200 existing URL) | `NewBookmark` → `SaveResult` |
| `update_bookmark` | write | `PATCH /api/v1/bookmarks/{id}` | `UpdateBookmarkInput` → `Bookmark` |
| `delete_bookmark` | write | `DELETE /api/v1/bookmarks/{id}` | `IdInput` → `Deleted` |
| `create_category` | write | `POST /api/v1/categories` | `CategoryInput` → `Category` |
| `update_category` | write | `PATCH /api/v1/categories/{id}` | `UpdateCategoryInput` → `Category` |

## Shape decisions

- One `Backend` trait method per tool. The Worker implements it over D1;
  tests implement it with an echo backend. `ToolDef::call` takes JSON,
  checks it against the input type (bad input is `invalid_input`, 400) and
  returns the output JSON, serialized once in struct field order.
- `save_bookmark` is an upsert by URL, so an agent can call it twice
  safely: a new URL is enriched and created (`created: true`); a known URL
  only gets the fields that were sent (`created: false`, no fetch). The
  result says where the title and category came from (`enrichment`), with
  notes when a fallback was used.
- `get_bookmark` takes an id or a slug, because OKF links use slugs.
- Limits are part of the schema (`minimum`, `maximum`, `maxLength`) and are
  also checked in code. Non-standard number formats (`int64`, `uint32`) are
  removed so every agent client accepts the schemas (`schema.rs`).
- Errors are `ToolError { kind, code, message }`. `kind` gives the HTTP
  status; `code` is stable snake_case (the `bookmarks-core` codes, plus
  `invalid_input`, `invalid_json`, `not_found`, `category_not_found`,
  `conflict`, `unauthorized`, `payload_too_large`, `rate_limited`,
  `method_not_allowed`, `internal`).

## OpenAPI and the drift test

`openapi(origin)` builds the OpenAPI 3.1 document from the registry: one
operation per tool (`operationId` = tool name, `x-scope`, bearer security on
writes), shared component schemas, and the error envelope.
`tests/registry.rs` proves that the document's method + path + operationId
set is exactly the registry, that every `$ref` resolves, that the router
reaches each tool with its example, and that schemas are self-contained.

## Agent views (ticket 07)

`agents` builds the other documents from the same list, for an origin:
`mcp_tool` (MCP `tools/list` entry with hints), `utcp_manual` (UTCP 1.0,
`http` call templates on `/api/v1`, bearer `${BOOKMARKS_TOKEN}` on write
tools, `X-Bookmarks-Surface: utcp`), `agent_card` (A2A 1.0) and `llms_txt`.
The MCP revisions served (`PROTOCOL_VERSIONS`) and `INSTRUCTIONS` live here
too. `tests/drift.rs` proves OpenAPI, UTCP, MCP and the card list the same
tools in the same order with the same input schemas once `$ref`s are
resolved; `tests/agent_docs.rs` checks each document's shape.

Every input refuses unknown fields (`deny_unknown_fields`, schema
`additionalProperties: false`), so a typo is an error, never dropped.
`UpdateBookmarkInput` lists its fields rather than flattening
`BookmarkPatch`, because serde cannot refuse unknown fields through
`flatten`. `"default": null` is removed from schemas (the TypeScript UTCP
client refuses `null` values).

```sh
cargo test -p bookmarks-tools
```

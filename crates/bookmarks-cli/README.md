# bookmarks — the Bookmarks CLI

Save, search, list and export your [Bookmarks](https://bookmarks.mobayilo.com)
from a terminal or an AI agent. One static binary; no prompts unless you
are at a terminal; `--json` on every command; stable exit codes.

Every command is a view of the tool registry
([`bookmarks-tools`](../bookmarks-tools/README.md), map decision D7): the
CLI builds each command at run time from the tool's REST binding and input
schema, and calls the same `/api/v1` route as every other interface. A new
tool becomes a command by itself; `src/spec.rs` only adds the command words,
positional values, flag names and examples (a drift test asks for them).

## Install

```sh
brew install adusingi/tap/bookmarks          # macOS and Linux (after the first release)
```

Or download the archive for your system from
[GitHub Releases](https://github.com/adusingi/bookmarks/releases) (tags
`cli-v*`: macOS arm64/x86_64, Linux x86_64/arm64 static musl), check it
against `SHA256SUMS` and put `bookmarks` on your `PATH`. From source:
`cargo install --path crates/bookmarks-cli` (Rust 1.88+).

## Sign in

Reads are public and need nothing. Writes need a personal access token:
sign in to your Bookmarks site, open `/admin/tokens`, create a token with
scope `write` (it is shown once), then:

```sh
bookmarks login                            # on a terminal: paste it (input hidden)
bookmarks login --with-token < token.txt   # scripts: first line of stdin
bookmarks status                           # server, token source, scope, expiry
bookmarks logout                           # removes the stored token (does not revoke it)
```

- The token is checked against the server, then stored in the OS keychain
  (macOS Keychain, Windows Credential Manager, Linux Secret Service), one
  entry per server (service `bookmarks-cli`, account = the server origin).
- **`BOOKMARKS_TOKEN` wins** over the keychain. Use it where there is no
  keychain (CI, containers, headless Linux): `export BOOKMARKS_TOKEN=bkm_…`.
  (Ticket 10 says `BOOKMARK_TOKEN`; the plural follows the naming rule,
  and matches the UTCP manual's `${BOOKMARKS_TOKEN}`.)
- `--server <url>` or `BOOKMARKS_SERVER` picks the site (default
  `https://bookmarks.mobayilo.com`; self-hosters use their own Worker).
  Plain `http` is refused except for `localhost`, so a token never travels
  unencrypted.

## Commands

| Command | Tool | Route |
|---|---|---|
| `bookmarks list [--category S] [--limit N] [--offset N]` | `list_bookmarks` | `GET /api/v1/bookmarks` |
| `bookmarks search <query> [--category S] [--limit N] [--offset N]` | `search_bookmarks` | `GET /api/v1/search` |
| `bookmarks get <id-or-slug>` | `get_bookmark` | `GET /api/v1/bookmarks/{id}` |
| `bookmarks categories list` | `list_categories` | `GET /api/v1/categories` |
| `bookmarks export okf <dir>` | `export_okf` | `GET /api/v1/export/okf` (JSON) |
| `bookmarks save [<url>…] [--title T] [--description D] [--category S]` | `save_bookmark` | `POST /api/v1/bookmarks` |
| `bookmarks update <id> [--title T] [--description D \| --clear-description] [--category S]` | `update_bookmark` | `PATCH /api/v1/bookmarks/{id}` |
| `bookmarks delete <id> [--yes]` | `delete_bookmark` | `DELETE /api/v1/bookmarks/{id}` |
| `bookmarks categories create <name> --slug S` | `create_category` | `POST /api/v1/categories` |
| `bookmarks categories update <id> --name N --slug S` | `update_category` | `PATCH /api/v1/categories/{id}` |
| `bookmarks login` / `logout` / `status` (alias `whoami`) | — | — |

`save`, `update`, `delete` and `categories create`/`update` need a token.
Every command has `--help` with examples. The flags `--category-slug` (schema
name) and `--category` are the same.

```sh
bookmarks list --category technology --limit 20
bookmarks search 東京 --json
bookmarks get rust-the-book-f4441b1
bookmarks categories list
bookmarks export okf ./knowledge                 # the same files as the Worker's zip (its knowledge/ folder)
bookmarks export okf - > bundle.json             # the bundle as JSON on stdout

bookmarks save https://developers.cloudflare.com/d1/
bookmarks save https://example.com/ --title "Example" --category technology
cat urls.txt | bookmarks save --json             # one URL per line; blank lines and # comments skipped
bookmarks update 42 --title "A better title" --clear-description
bookmarks delete 42 --yes
bookmarks categories create Cooking --slug cooking
bookmarks categories update 12 --name Misc --slug misc
```

- **`--dry-run`** (every tool command) prints the request instead of
  sending it: method, URL, headers (token shown as `bkm_abcd…`) and body.
- **`save`** with several URLs (arguments or stdin) saves them one by one
  and goes on after a failed URL; it stops at an auth error or the rate
  limit. `--title`, `--description` and `--category` apply to one URL only.
  Saving a URL twice updates it (`created: false`): retries are safe.
- **`delete`** asks on a terminal; without one it needs `--yes`.
- **`export okf <dir>`** makes `<dir>` and needs it empty (`--force` writes
  over same-named files; other files stay). Paths from the server are
  checked: nothing is written outside `<dir>`.

## Output

- Text for people: tables for lists, `key: value` for one bookmark, notes
  from enrichment. Colour only on a terminal without `NO_COLOR`.
- `--json`: stdout is the REST `data` **exactly as the server sent it**
  (one line): `list`/`search` → `{bookmarks, total, limit, offset}`;
  `get`/`update` → a bookmark `{id, url, title, description, type, tags,
  slug, createdAt, category: {id, name, slug}}`; `save` → `{bookmark,
  created, enrichment: {titleSource, categorySource, notes}}`; `delete` →
  `{id, deleted}`; `categories list` → `{categories: [{id, name, slug,
  count}]}`; `categories create`/`update` → `{id, name, slug}`. The
  schemas are in `/api/v1/openapi.json`. Batch `save` prints one line per
  URL (JSON Lines).
- CLI-made JSON: `export okf <dir>` → `{dir, files, generatedAt}`; `login`
  → `{server, stored, token, info}`; `logout` → `{server, removed}`;
  `status` → `{version, server, reachable, token: {source, token} | null,
  auth, info}` with `auth` one of `write`, `read`, `none`, `invalid`,
  `unknown`, and `info` the server's `{kind, scope, name?, expires_at?,
  resource?}` (or `null`);
  `--dry-run` → `{dryRun, method, url, headers, body}`.
- Errors: one line on stderr, `error: <message> (<code>); hint: <what to do>`;
  with `--json`, `{"error": {"code", "message", "hint", "status", "url"}}`
  (`status` when the server answered, `url` in a batch save). The `code` is
  the server's (`not_found`, `invalid_url`, `conflict`, `invalid_token`,
  `insufficient_scope`, `rate_limited`…) or the CLI's (`usage_error`,
  `no_token`, `network_error`, `keychain_error`, `export_error`, `cancelled`).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | success |
| 1 | local failure: a file, the keychain, a cancelled delete (or a bug) |
| 2 | usage error: unknown command or flag, missing value, no URL, `delete` without `--yes` off a terminal |
| 3 | auth: no token, a wrong/expired/revoked token (401), or a read-only token on a write (403) |
| 4 | not found (404): bookmark, category, route |
| 5 | invalid input or conflict (400, 409, 413) |
| 6 | rate limited (429): wait a minute and retry |
| 7 | network or server error (cannot connect, timeout, 5xx, an answer that is not the Bookmarks API) |

## HTTP

`reqwest` with rustls (aws-lc-rs) and the platform's certificate
verifier, no OpenSSL. 10 s to connect, 90 s per call (a save may read the
page and ask the AI). Headers: `User-Agent: bookmarks-cli/<version>`,
`X-Bookmarks-Surface: cli` (metrics, ticket 09), `Accept:
application/json` (so `export okf` gets JSON, not the zip), and
`Authorization: Bearer` on write tools only. `login` and `status` check
the token with `GET /api/v1/token` (auth introspection, not a tool): kind,
scope, name and expiry; it never returns the token.

## Tests

```sh
cargo test -p bookmarks-cli          # drift, argument → request, rendering, export paths
bash scripts/cli-e2e.sh              # every command against wrangler dev on a fresh local D1
```

- `tests/drift.rs`: every registry tool is a command and every command a
  tool (except login, logout, status); every input field is an argument;
  every `--help` example parses; write commands say they need a token.
- `tests/requests.rs`: arguments → method, URL, query and body for every command.
- `tests/live.rs` (ignored; run by `scripts/cli-e2e.sh`, which makes a
  write token straight in the local D1): save (single, twice, stdin
  batch), search, list, get (id and slug), update, delete, categories
  list/create/update/conflict, exit codes 3/4/5, and `export okf` equal to
  the Worker's zip, file by file.

Release builds: `bash scripts/cli-dist.sh <target> dist` (used by
`.github/workflows/release-cli.yml`; owner steps in
[`docs/RUNBOOK.md`](../../docs/RUNBOOK.md#release-the-cli)).

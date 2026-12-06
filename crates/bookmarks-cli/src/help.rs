//! Help texts that are not in the registry: the overview, exit codes and
//! the auth commands.

/// After `bookmarks --help`.
pub const MAIN: &str = "\
Reads (list, search, get, categories list, export okf) are public. Writes
(save, update, delete, categories create/update) need a personal access token:
create one at <server>/admin/tokens, then `bookmarks login`, or set
BOOKMARKS_TOKEN (it wins over the keychain).

Examples:
  bookmarks save https://developers.cloudflare.com/d1/
  bookmarks search cloudflare --json
  bookmarks list --category technology --limit 20
  cat urls.txt | bookmarks save
  bookmarks export okf ./knowledge
  bookmarks --server http://localhost:8787 status
  bookmarks <command> --help        (every command has examples)

Output: text for people; --json prints the REST API `data` exactly (one
line; errors as {\"error\": {...}} on stderr). --dry-run prints the request
instead of sending it. No prompts without a terminal. No colour with --json,
NO_COLOR, or when stdout is not a terminal.

Exit codes:
  0  success
  1  local failure: a file, the keychain (or a bug)
  2  usage error: unknown command or flag, missing value
  3  auth: no token, a wrong/expired/revoked token, or a read-only token
  4  not found
  5  invalid input or conflict (the server refused the values)
  6  rate limited: wait a minute and retry
  7  network or server error";

/// After `bookmarks login --help`.
pub const LOGIN: &str = "\
Create the token at <server>/admin/tokens (scope write; it is shown once).
The token is checked against the server, then stored in the OS keychain
(macOS Keychain, Windows Credential Manager, Linux Secret Service) under
the server's origin. BOOKMARKS_TOKEN, when set, wins over the stored token;
use it where there is no keychain (CI, containers, headless Linux).
Without --token or --with-token, login asks for the token only on a
terminal (input hidden); otherwise it fails with exit 2.

Examples:
  bookmarks login
  bookmarks login --with-token < token.txt
  pbpaste | bookmarks login --with-token
  bookmarks --server http://localhost:8787 login --with-token --no-verify < token.txt";

/// After `bookmarks logout --help`.
pub const LOGOUT: &str = "\
Removes the stored token for the server (running it twice is fine). It does
not revoke the token: do that at <server>/admin/tokens.

Examples:
  bookmarks logout
  bookmarks --server http://localhost:8787 logout --json";

/// After `bookmarks status --help`.
pub const STATUS: &str = "\
Shows the server, where the token comes from (BOOKMARKS_TOKEN or the
keychain) and what the server lets it do: write, read, none (no token) or
invalid. The check sends an empty write that the server refuses after the
auth check, so it changes nothing. Exit 3 when the token is refused, 7 when
the server cannot be reached.

Examples:
  bookmarks status
  bookmarks whoami --json";

/// After the generated `--help` of a write command.
pub const WRITE_NOTE: &str =
    "Needs a personal access token with scope write (bookmarks login, or BOOKMARKS_TOKEN).";

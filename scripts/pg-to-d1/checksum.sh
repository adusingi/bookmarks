#!/usr/bin/env bash
# Row counts and checksums of the Bookmarks data, the same on Postgres and
# D1, to prove the move kept every row (map decision D6, ticket 08).
#
#   checksum.sh pg <DATABASE_URL>        Postgres, with a local psql
#   checksum.sh pg-json <pg-rows.json>   Postgres rows exported with
#                                        checksum-rows.sql (no network
#                                        access to the database needed)
#   checksum.sh d1 [wrangler flags…]     D1: --remote, --local, or
#                                        --local --persist-to DIR
#
# Prints two lines, for example:
#   categories 14 3f1c…   (id, name, slug, created_at)
#   resources 10 9ab2…    (id, url, slug, created_at)
# Run it on both sides and compare: the output must be identical.
#
# Each row becomes one compact JSON array, rows in id order, and sha256 is
# taken over those lines. jq writes both sides, so string escapes do not
# depend on the database. created_at is the D1 canonical text
# YYYY-MM-DDTHH:MM:SS.ffffffZ (UTC, microseconds); checksum-rows.sql builds
# the same text from the Postgres timestamptz. D1 database name:
# $D1_DATABASE (default bookmarks). Needs jq; the d1 side runs wrangler from
# the repo root.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
DB="${D1_DATABASE:-bookmarks}"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum | cut -d' ' -f1; else shasum -a 256 | cut -d' ' -f1; fi
}

# stdin: {"categories": [rows], "resources": [rows]}; prints the two lines.
summarise() {
  local all table
  all="$(cat)"
  for table in categories resources; do
    printf '%s %s %s\n' "$table" \
      "$(jq ".$table | length" <<<"$all")" \
      "$(jq -c ".$table[]" <<<"$all" | sha256)"
  done
}

d1_rows() { # $1 table, $2 text column, rest: wrangler flags
  local table="$1" col="$2"
  shift 2
  (cd "$ROOT" && pnpm exec wrangler d1 execute "$DB" "$@" --json \
    --command "SELECT id, $col AS t, slug, created_at FROM $table ORDER BY id") |
    jq -c '[.[0].results[] | [.id, .t, .slug, .created_at]]'
}

case "${1:-}" in
  pg)
    url="${2:?usage: checksum.sh pg <DATABASE_URL>}"
    psql "$url" -X -A -t -v ON_ERROR_STOP=1 -f "$HERE/checksum-rows.sql" | summarise
    ;;
  pg-json)
    summarise <"${2:?usage: checksum.sh pg-json <pg-rows.json>}"
    ;;
  d1)
    shift
    [ "$#" -gt 0 ] || { echo "usage: checksum.sh d1 --remote|--local [flags]" >&2; exit 2; }
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    d1_rows categories name "$@" >"$tmp/c.json"
    d1_rows resources url "$@" >"$tmp/r.json"
    jq -n -c --slurpfile c "$tmp/c.json" --slurpfile r "$tmp/r.json" \
      '{categories: $c[0], resources: $r[0]}' | summarise
    ;;
  *)
    sed -n '2,23p' "$0" >&2
    exit 2
    ;;
esac

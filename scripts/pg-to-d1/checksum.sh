#!/usr/bin/env bash
# Row counts and checksums of the Bookmarks data, the same on Postgres and
# D1, to prove the move kept every row (map decision D6, ticket 08).
#
#   checksum.sh pg <DATABASE_URL>
#   checksum.sh d1 [wrangler d1 execute flags…]     e.g. --remote, --local,
#                                                   --local --persist-to DIR
#
# Prints two lines, for example:
#   categories 14 3f1c…   (id, name, slug, created_at)
#   resources 10 9ab2…    (id, url, slug, created_at)
# Run both sides and compare the output; it must be identical.
#
# Each row becomes one compact JSON array, rows in id order, and the sha256
# is taken over those lines. jq writes both sides, so string escapes do not
# depend on the database. created_at is the D1 canonical text
# YYYY-MM-DDTHH:MM:SS.ffffffZ (UTC, microseconds); Postgres builds the same
# text from its timestamptz. D1 database name: $D1_DATABASE (default
# bookmarks). Needs jq; the d1 side runs wrangler from the repo root.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DB="${D1_DATABASE:-bookmarks}"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum | cut -d' ' -f1; else shasum -a 256 | cut -d' ' -f1; fi
}

# stdin: a JSON array of row arrays; prints "<count> <sha256>".
summarise() {
  local rows
  rows="$(cat)"
  printf '%s %s\n' "$(jq 'length' <<<"$rows")" "$(jq -c '.[]' <<<"$rows" | sha256)"
}

PG_TS="to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')"

pg_rows() { # $1 url, $2 table, $3 text column
  psql "$1" -X -A -t -v ON_ERROR_STOP=1 -c "SELECT coalesce(json_agg(json_build_array(id, $3, slug, $PG_TS) ORDER BY id), '[]') FROM $2"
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
    echo "categories $(pg_rows "$url" categories name | summarise)"
    echo "resources $(pg_rows "$url" resources url | summarise)"
    ;;
  d1)
    shift
    [ "$#" -gt 0 ] || { echo "usage: checksum.sh d1 --remote|--local [flags]" >&2; exit 2; }
    echo "categories $(d1_rows categories name "$@" | summarise)"
    echo "resources $(d1_rows resources url "$@" | summarise)"
    ;;
  *)
    sed -n '2,19p' "$0" >&2
    exit 2
    ;;
esac

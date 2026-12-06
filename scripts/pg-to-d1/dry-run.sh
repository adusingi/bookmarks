#!/usr/bin/env bash
# Rehearse the Postgres → D1 move on this machine (ticket 08).
#
#   dry-run.sh [data.sql]     default: fixtures/pg/dump.sql
#
# 1. Starts a throwaway Postgres (Homebrew/apt `initdb`, `pg_ctl`) with the
#    old schema (postgres-schema.sql) and loads the data (a pg_dump
#    --data-only file: the frozen fixtures, or a production export).
# 2. Exports it again with `pg_dump --data-only`, as the cutover does.
# 3. Runs the importer, applies the D1 migrations to a fresh local D1 and
#    executes the import SQL (`wrangler d1 … --local`, nothing remote).
# 4. Runs checksum.sh on both sides and fails unless they are equal.
# Everything lives in a temp folder and is removed at the end; the
# Postgres server is stopped on any exit. Port: $DRY_PG_PORT (54332).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DATA="${1:-$ROOT/fixtures/pg/dump.sql}"
PORT="${DRY_PG_PORT:-54332}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/bookmarks-dry-run.XXXXXX")"
PG="postgres://postgres@localhost:$PORT/bookmarks"
CHECK="$ROOT/scripts/pg-to-d1/checksum.sh"

cleanup() {
  pg_ctl -D "$WORK/pg" -m fast stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT

echo "== 1. Postgres with $DATA"
initdb -D "$WORK/pg" -U postgres -E UTF8 --locale-provider=builtin --builtin-locale=C.UTF-8 >/dev/null
pg_ctl -D "$WORK/pg" -l "$WORK/pg.log" -w \
  -o "-p $PORT -k $WORK -c listen_addresses=localhost -c timezone=UTC" start >/dev/null
createdb -h localhost -p "$PORT" -U postgres bookmarks
psql -q -X -v ON_ERROR_STOP=1 "$PG" -f "$ROOT/scripts/pg-to-d1/postgres-schema.sql"
psql -q -X -v ON_ERROR_STOP=1 "$PG" -f "$DATA" >/dev/null

echo "== 2. pg_dump --data-only"
pg_dump --data-only --no-owner --table=categories --table=resources "$PG" >"$WORK/dump.sql"

echo "== 3. importer + local D1"
cargo run --quiet --locked -p bookmarks-pg-to-d1 -- "$WORK/dump.sql" \
  --out "$WORK/import.sql" --report "$WORK/import-report.md"
cat "$WORK/import-report.md"
(cd "$ROOT" && pnpm exec wrangler d1 migrations apply bookmarks --local \
  --persist-to "$WORK/d1" >/dev/null)
(cd "$ROOT" && pnpm exec wrangler d1 execute bookmarks --local \
  --persist-to "$WORK/d1" --file "$WORK/import.sql" >/dev/null)

echo "== 4. checksums"
"$CHECK" pg "$PG" | tee "$WORK/pg.txt"
"$CHECK" d1 --local --persist-to "$WORK/d1" | tee "$WORK/d1.txt"
if diff -u "$WORK/pg.txt" "$WORK/d1.txt"; then
  echo "OK: Postgres and D1 match (row counts and checksums)"
else
  echo "FAIL: Postgres and D1 differ" >&2
  exit 1
fi

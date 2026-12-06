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
# 4. Runs checksum.sh on both sides (Postgres directly and through the
#    checksum-rows.sql JSON, as on the Dokploy server) and fails unless all
#    three are equal.
# 5. Rollback backup: `wrangler d1 export` of that D1, loaded into a second
#    fresh local D1, must give the same checksums again.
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
# `wrangler d1 export` has no --persist-to: local state lives next to the
# config. Each local D1 here gets a copy of wrangler.jsonc in its own folder
# (migrations_dir made absolute), so the repo's .wrangler/ is never touched.
local_d1() { # $1 folder; prints the wrangler flags for that D1
  mkdir -p "$1"
  sed "s|\"migrations_dir\": \"migrations\"|\"migrations_dir\": \"$ROOT/migrations\"|" \
    "$ROOT/wrangler.jsonc" >"$1/wrangler.jsonc"
  echo "--local --config $1/wrangler.jsonc"
}
wr() { (cd "$ROOT" && pnpm exec wrangler "$@" >/dev/null); }
read -r -a D1 <<<"$(local_d1 "$WORK/d1")"
wr d1 migrations apply bookmarks "${D1[@]}"
wr d1 execute bookmarks "${D1[@]}" --file "$WORK/import.sql"

echo "== 4. checksums"
"$CHECK" pg "$PG" | tee "$WORK/pg.txt"
psql -X -A -t "$PG" <"$ROOT/scripts/pg-to-d1/checksum-rows.sql" >"$WORK/pg-rows.json"
"$CHECK" pg-json "$WORK/pg-rows.json" >"$WORK/pg-json.txt"
"$CHECK" d1 "${D1[@]}" | tee "$WORK/d1.txt"
diff -u "$WORK/pg.txt" "$WORK/pg-json.txt"
diff -u "$WORK/pg.txt" "$WORK/d1.txt" || { echo "FAIL: Postgres and D1 differ" >&2; exit 1; }

echo "== 5. D1 export round trip (rollback backup)"
wr d1 export bookmarks "${D1[@]}" --output "$WORK/d1-export.sql"
read -r -a D1R <<<"$(local_d1 "$WORK/d1-restored")"
wr d1 execute bookmarks "${D1R[@]}" --file "$WORK/d1-export.sql"
"$CHECK" d1 "${D1R[@]}" >"$WORK/d1-restored.txt"
diff -u "$WORK/d1.txt" "$WORK/d1-restored.txt" || { echo "FAIL: D1 export does not restore" >&2; exit 1; }

echo "OK: Postgres, the pg-rows JSON, D1 and the restored D1 export match"

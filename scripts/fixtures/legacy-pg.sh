#!/usr/bin/env bash
# Legacy-API and Postgres-dump fixtures (ticket 02): start a throwaway
# Postgres, run scripts/gen-legacy-fixtures.ts against it, then dump the
# data the way the production move will (pg_dump --data-only, and a JSON
# export). Needs the Postgres 17+ client and server binaries on PATH.
#
# The cluster uses the builtin C.UTF-8 provider: code-point order (as the
# production postgres:16-alpine image sorts: musl collates by code point)
# and Unicode case mapping for ILIKE. Its time zone is Asia/Tokyo, so the
# dump holds +09 offsets and the importer must convert them.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TMP="$(mktemp -d)"
PORT="${FIXTURE_PG_PORT:-54329}"

initdb -D "$TMP/data" -U postgres -E UTF8 --locale-provider=builtin --builtin-locale=C.UTF-8 >/dev/null
pg_ctl -D "$TMP/data" -l "$TMP/log" -w \
  -o "-p $PORT -k $TMP -c listen_addresses=localhost -c timezone=Asia/Tokyo" start >/dev/null
cleanup() {
  pg_ctl -D "$TMP/data" -m immediate stop >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

createdb -h localhost -p "$PORT" -U postgres bookmarks
export DATABASE_URL="postgres://postgres@localhost:$PORT/bookmarks"

cd "$ROOT"
pnpm exec tsx scripts/gen-legacy-fixtures.ts

pg_dump -h localhost -p "$PORT" -U postgres --data-only --no-owner \
  --table=categories --table=resources bookmarks \
  | grep -v -E '^-- Dumped (from|by)|^\\(un)?restrict ' >fixtures/pg/dump.sql

psql -h localhost -p "$PORT" -U postgres -At bookmarks >fixtures/pg/export.json <<'SQL'
SELECT jsonb_pretty(jsonb_build_object(
  'categories', (SELECT coalesce(jsonb_agg(to_jsonb(c) ORDER BY c.id), '[]') FROM categories c),
  'resources', (SELECT coalesce(jsonb_agg(to_jsonb(r) ORDER BY r.id), '[]') FROM resources r),
  'sequences', jsonb_build_object(
    'categories', (SELECT last_value FROM categories_id_seq),
    'resources', (SELECT last_value FROM resources_id_seq))));
SQL
echo "wrote fixtures/pg/dump.sql and fixtures/pg/export.json"

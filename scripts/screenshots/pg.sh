#!/usr/bin/env bash
# A throwaway Postgres with the screenshot data (ticket 03).
#   pg.sh start   start it on $SHOT_PG_PORT (default 54331), load schema + seed
#   pg.sh dump    pg_dump the data for scripts/pg-to-d1 (stdout)
#   pg.sh stop    stop it and delete the cluster
# Same cluster settings as the old legacy fixtures (builtin C.UTF-8:
# code-point order, as production).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIR="${SHOT_PG_DIR:-${TMPDIR:-/tmp}/bookmarks-shot-pg}"
PORT="${SHOT_PG_PORT:-54331}"

case "${1:-}" in
  start)
    rm -rf "$DIR" && mkdir -p "$DIR"
    initdb -D "$DIR/data" -U postgres -E UTF8 --locale-provider=builtin --builtin-locale=C.UTF-8 >/dev/null
    pg_ctl -D "$DIR/data" -l "$DIR/log" -w \
      -o "-p $PORT -k $DIR -c listen_addresses=localhost -c timezone=UTC" start >/dev/null
    createdb -h localhost -p "$PORT" -U postgres bookmarks
    for f in "$ROOT"/db/migrations/*.sql; do
      sed 's/--> statement-breakpoint//g' "$f" | psql -q -h localhost -p "$PORT" -U postgres -v ON_ERROR_STOP=1 bookmarks
    done
    psql -q -h localhost -p "$PORT" -U postgres -v ON_ERROR_STOP=1 bookmarks <<'SQL'
ALTER TABLE resources ALTER COLUMN slug SET NOT NULL;
ALTER TABLE resources ADD CONSTRAINT resources_slug_unique UNIQUE (slug);
SQL
    psql -q -h localhost -p "$PORT" -U postgres -v ON_ERROR_STOP=1 bookmarks -f "$ROOT/scripts/screenshots/seed.sql" >/dev/null
    echo "postgres://postgres@localhost:$PORT/bookmarks"
    ;;
  dump)
    pg_dump -h localhost -p "$PORT" -U postgres --data-only --no-owner \
      --table=categories --table=resources bookmarks
    ;;
  stop)
    pg_ctl -D "$DIR/data" -m fast stop >/dev/null 2>&1 || true
    rm -rf "$DIR"
    ;;
  *)
    echo "usage: $0 start|dump|stop" >&2
    exit 2
    ;;
esac

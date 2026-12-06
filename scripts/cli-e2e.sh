#!/usr/bin/env bash
# End-to-end test of the bookmarks CLI (crates/bookmarks-cli/tests/live.rs)
# against `wrangler dev` on a fresh local D1. Makes a write token straight
# in the local database, runs the ignored test, then stops wrangler and
# deletes the database. Needs pnpm install, worker-build and a free port.
#
#   bash scripts/cli-e2e.sh            # port 8799
#   PORT=8800 bash scripts/cli-e2e.sh
set -euo pipefail
cd "$(dirname "$0")/.."

PORT="${PORT:-8799}"
STATE="$(mktemp -d)"
LOG="$STATE/wrangler-dev.log"
DEV_PID=""

# Stop wrangler and every process under it (workerd), then remove the state.
kill_tree() {
  local pid="$1" child
  for child in $(pgrep -P "$pid" 2>/dev/null); do
    kill_tree "$child"
  done
  kill "$pid" 2>/dev/null || true
}
cleanup() {
  if [ -n "$DEV_PID" ]; then
    kill_tree "$DEV_PID"
    wait "$DEV_PID" 2>/dev/null || true
  fi
  rm -rf "$STATE"
}
trap cleanup EXIT

# Another server on the port would answer instead of ours (and refuse our token).
if curl -s -o /dev/null "http://localhost:$PORT/"; then
  echo "port $PORT is in use; pick another: PORT=8800 bash scripts/cli-e2e.sh" >&2
  exit 1
fi

# bkm_ + 43 URL-safe characters, like /admin/tokens makes; D1 keeps the SHA-256.
TOKEN="bkm_$(openssl rand -base64 48 | tr '+/' '-_' | tr -d '=\n' | cut -c1-43)"
HASH="$(printf '%s' "$TOKEN" | shasum -a 256 | cut -d' ' -f1)"

pnpm exec wrangler d1 migrations apply bookmarks --local --persist-to "$STATE" >/dev/null
pnpm exec wrangler d1 execute bookmarks --local --persist-to "$STATE" --command \
  "INSERT INTO personal_tokens (name, token_hash, hint, scope, created_at) VALUES ('cli-e2e', '$HASH', '${TOKEN:0:8}', 'write', 0)" >/dev/null

pnpm exec wrangler dev --port "$PORT" --persist-to "$STATE" >"$LOG" 2>&1 &
DEV_PID=$!

# The first run compiles the Worker; wait up to 5 minutes for it to answer.
for _ in $(seq 1 300); do
  if curl -fsS "http://localhost:$PORT/api/v1/categories" >/dev/null 2>&1; then
    break
  fi
  if ! kill -0 "$DEV_PID" 2>/dev/null; then
    cat "$LOG"
    echo "wrangler dev stopped" >&2
    exit 1
  fi
  sleep 1
done

BOOKMARKS_TEST_SERVER="http://localhost:$PORT" BOOKMARKS_TOKEN="$TOKEN" \
  cargo test -p bookmarks-cli --test live -- --ignored --nocapture

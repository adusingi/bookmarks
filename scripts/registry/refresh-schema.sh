#!/usr/bin/env bash
# Fetch the MCP Registry JSON Schema that server.json names in "$schema"
# into scripts/registry/server.schema.json, then validate server.json
# against it (cargo test, tests/registry.rs).
#
#   pnpm registry:validate
#
# For a new schema version: change "$schema" in server.json, run this, and
# commit both files. The test runs offline on the vendored copy.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
url="$(node -e 'process.stdout.write(require(process.argv[1]).$schema)' "$root/server.json")"
case "$url" in
  https://static.modelcontextprotocol.io/schemas/*) ;;
  *) echo "server.json: \$schema must be an official registry schema URL, got: $url" >&2; exit 1 ;;
esac

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
curl -fsS -H 'accept: application/json' -o "$tmp" "$url"
node -e 'JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"))' "$tmp"
mv "$tmp" "$root/scripts/registry/server.schema.json"
trap - EXIT
echo "schema: $url"

cargo test --quiet -p bookmarks-worker --test registry

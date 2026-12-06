#!/usr/bin/env bash
# Build and sign the "Save to Bookmarks" iOS Shortcut (ticket 04).
# Needs macOS (the `shortcuts` command signs the file; iOS imports only
# signed files). Output: web/public/shortcut/save-to-bookmarks.shortcut,
# served by the Worker's static assets at /shortcut/save-to-bookmarks.shortcut.
#
#   bash scripts/shortcut/build.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/web/public/shortcut/save-to-bookmarks.shortcut"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

python3 -I "$ROOT/scripts/shortcut/build.py" "$TMP/unsigned.shortcut"
mkdir -p "$(dirname "$OUT")"
shortcuts sign --mode anyone --input "$TMP/unsigned.shortcut" --output "$OUT"
echo "signed: $OUT ($(wc -c < "$OUT" | tr -d ' ') bytes)"

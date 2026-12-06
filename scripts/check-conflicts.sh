#!/usr/bin/env bash
# Fails when a tracked text file still has git merge-conflict markers: a
# line that starts with "<<<<<<< " or ">>>>>>> ", or is exactly "=======".
# Binary files (WebP screenshots, fonts) are skipped (git grep -I).
# Run: pnpm check:conflicts (CI runs it on every push and PR).
set -euo pipefail

cd "$(dirname "$0")/.."
if git grep -n -I -E '^(<{7} |>{7} |={7}$)' -- .; then
  echo "error: merge-conflict markers above; resolve them before committing" >&2
  exit 1
fi
echo "no merge-conflict markers"

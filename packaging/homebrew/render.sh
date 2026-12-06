#!/usr/bin/env bash
# Print packaging/homebrew/bookmarks.rb for one released version, with the
# checksums from that release's SHA256SUMS (needs gh, signed in).
#
#   bash packaging/homebrew/render.sh 0.1.0 > ../homebrew-tap/Formula/bookmarks.rb
#   bash packaging/homebrew/render.sh 0.1.0 path/to/SHA256SUMS   # offline
set -euo pipefail

VERSION="${1:?usage: render.sh <version> [SHA256SUMS file]}"
HERE="$(cd "$(dirname "$0")" && pwd)"

if [ -n "${2:-}" ]; then
  SUMS="$(cat "$2")"
else
  SUMS="$(gh release download "cli-v$VERSION" --repo adusingi/bookmarks --pattern SHA256SUMS --output -)"
fi

sum_for() {
  local target="$1" sum
  sum="$(printf '%s\n' "$SUMS" | awk -v f="bookmarks-$VERSION-$target.tar.gz" '$2 == f { print $1 }')"
  if [ -z "$sum" ]; then
    echo "no checksum for bookmarks-$VERSION-$target.tar.gz in SHA256SUMS" >&2
    exit 1
  fi
  printf '%s' "$sum"
}

MAC_ARM="$(sum_for aarch64-apple-darwin)"
MAC_INTEL="$(sum_for x86_64-apple-darwin)"
LINUX_ARM="$(sum_for aarch64-unknown-linux-musl)"
LINUX_INTEL="$(sum_for x86_64-unknown-linux-musl)"

# The template's header comment is for this repo, not the tap: drop it.
sed \
  -e "s/@VERSION@/$VERSION/g" \
  -e "s/@SHA256_AARCH64_APPLE_DARWIN@/$MAC_ARM/" \
  -e "s/@SHA256_X86_64_APPLE_DARWIN@/$MAC_INTEL/" \
  -e "s/@SHA256_AARCH64_UNKNOWN_LINUX_MUSL@/$LINUX_ARM/" \
  -e "s/@SHA256_X86_64_UNKNOWN_LINUX_MUSL@/$LINUX_INTEL/" \
  "$HERE/bookmarks.rb" |
  sed -e '1,/^class Bookmarks/{/^#/d;}'

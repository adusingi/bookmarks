#!/usr/bin/env bash
# Build one release archive of the bookmarks CLI (used by
# .github/workflows/release-cli.yml; runs the same on a laptop).
#
#   bash scripts/cli-dist.sh <rust-target> <out-dir>
#   bash scripts/cli-dist.sh aarch64-apple-darwin dist
#
# Writes <out-dir>/bookmarks-<version>-<target>.tar.gz (the binary, README
# and LICENSE in a folder of the same name) and its .sha256. Linux targets
# are musl: one static binary for every distribution (needs musl-tools).
set -euo pipefail

TARGET="${1:?usage: cli-dist.sh <rust-target> <out-dir>}"
OUT="${2:?usage: cli-dist.sh <rust-target> <out-dir>}"
cd "$(dirname "$0")/.."

VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' crates/bookmarks-cli/Cargo.toml | head -n 1)"
NAME="bookmarks-$VERSION-$TARGET"

case "$TARGET" in
  *-linux-musl)
    # aws-lc-sys (rustls' crypto) compiles C: use the musl wrapper.
    export "CC_${TARGET//-/_}=musl-gcc"
    ;;
esac

# Release binaries carry no symbol table (smaller download).
CARGO_PROFILE_RELEASE_STRIP=symbols \
  cargo build --locked --release -p bookmarks-cli --target "$TARGET"

BIN="${CARGO_TARGET_DIR:-target}/$TARGET/release/bookmarks"
STAGE="$(mktemp -d)"
mkdir -p "$STAGE/$NAME" "$OUT"
cp "$BIN" crates/bookmarks-cli/README.md LICENSE "$STAGE/$NAME/"
tar -C "$STAGE" -czf "$OUT/$NAME.tar.gz" "$NAME"
rm -rf "$STAGE"

cd "$OUT"
if command -v sha256sum >/dev/null; then
  sha256sum "$NAME.tar.gz" >"$NAME.tar.gz.sha256"
else
  shasum -a 256 "$NAME.tar.gz" >"$NAME.tar.gz.sha256"
fi
echo "$OUT/$NAME.tar.gz ($(wc -c <"$NAME.tar.gz" | tr -d ' ') bytes)"

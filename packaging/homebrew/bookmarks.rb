# Homebrew formula TEMPLATE for the bookmarks CLI (crates/bookmarks-cli).
#
# It lives in the tap repository adusingi/homebrew-tap as Formula/bookmarks.rb,
# so `brew install adusingi/tap/bookmarks` works. Fill it in after each
# release (docs/RUNBOOK.md, "Release the CLI"):
#
#   VERSION=0.1.0
#   bash packaging/homebrew/render.sh "$VERSION" > ../homebrew-tap/Formula/bookmarks.rb
#
# render.sh downloads SHA256SUMS from the GitHub release and replaces
# every @PLACEHOLDER@ below. The archives are prebuilt (scripts/cli-dist.sh);
# Linux builds are static musl binaries.
class Bookmarks < Formula
  desc "Save, search, list and export your Bookmarks from a terminal or an agent"
  homepage "https://github.com/adusingi/bookmarks/tree/main/crates/bookmarks-cli"
  version "@VERSION@"
  license "MIT"

  base = "https://github.com/adusingi/bookmarks/releases/download/cli-v@VERSION@"

  on_macos do
    on_arm do
      url "#{base}/bookmarks-@VERSION@-aarch64-apple-darwin.tar.gz"
      sha256 "@SHA256_AARCH64_APPLE_DARWIN@"
    end
    on_intel do
      url "#{base}/bookmarks-@VERSION@-x86_64-apple-darwin.tar.gz"
      sha256 "@SHA256_X86_64_APPLE_DARWIN@"
    end
  end

  on_linux do
    on_arm do
      url "#{base}/bookmarks-@VERSION@-aarch64-unknown-linux-musl.tar.gz"
      sha256 "@SHA256_AARCH64_UNKNOWN_LINUX_MUSL@"
    end
    on_intel do
      url "#{base}/bookmarks-@VERSION@-x86_64-unknown-linux-musl.tar.gz"
      sha256 "@SHA256_X86_64_UNKNOWN_LINUX_MUSL@"
    end
  end

  def install
    bin.install "bookmarks"
    doc.install "README.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/bookmarks --version")
    dry_run = shell_output("#{bin}/bookmarks save https://example.com/ --dry-run --json")
    assert_match '"dryRun":true', dry_run
  end
end

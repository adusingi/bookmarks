/**
 * Pixel diff of the "before" (Next.js) and "after" (Worker) screenshots
 * (ticket 03). Prints a markdown table: each pair, its size and the share of
 * different pixels (pixelmatch, threshold 0.1, antialiasing ignored).
 * Reads the lossless WebP screenshots (decoded with `dwebp`) and writes a
 * red-on-grey diff PNG for every pair that differs.
 *
 *   tsx scripts/screenshots/diff.ts <before-dir> <after-dir> <diff-dir>
 */

import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import pixelmatch from "pixelmatch";
import { PNG } from "pngjs";

const [, , BEFORE = "docs/rust-agent/screenshots/before", AFTER = "docs/rust-agent/screenshots/after", OUT = "diff"] =
  process.argv;

type Row = { name: string; size: string; diff: number; percent: string };

const TMP = mkdtempSync(join(tmpdir(), "bookmarks-diff-"));

/** Decode a WebP screenshot to pixels. */
function load(dir: string, name: string): PNG {
  const png = join(TMP, "decoded.png");
  execFileSync("dwebp", ["-quiet", join(dir, name), "-o", png]);
  return PNG.sync.read(readFileSync(png));
}

function compare(name: string): Row {
  const a = load(BEFORE, name);
  const b = load(AFTER, name);
  if (a.width !== b.width || a.height !== b.height) {
    return { name, size: `${a.width}×${a.height} vs ${b.width}×${b.height}`, diff: -1, percent: "size differs" };
  }
  const out = new PNG({ width: a.width, height: a.height });
  const diff = pixelmatch(a.data, b.data, out.data, a.width, a.height, { threshold: 0.1 });
  if (diff > 0) {
    mkdirSync(OUT, { recursive: true });
    writeFileSync(join(OUT, name.replace(/\.webp$/, ".png")), PNG.sync.write(out));
  }
  const percent = ((diff / (a.width * a.height)) * 100).toFixed(3);
  return { name, size: `${a.width}×${a.height}`, diff, percent: `${percent} %` };
}

const names = readdirSync(BEFORE).filter((n) => n.endsWith(".webp")).sort();
const rows = names.map(compare);
rmSync(TMP, { recursive: true, force: true });
console.log("| Screenshot | Size | Different pixels | % |");
console.log("|---|---|---:|---:|");
for (const r of rows) console.log(`| ${r.name} | ${r.size} | ${r.diff < 0 ? "—" : r.diff} | ${r.percent} |`);
const differing = rows.filter((r) => r.diff !== 0).length;
console.log(`\n${rows.length} pairs, ${differing} with a difference.`);

/**
 * Golden fixtures: run today's TypeScript code and write its outputs to
 * `fixtures/*.json`. `crates/bookmarks-core` tests read these files, so the
 * Rust core is proven against the real TS behaviour, not against a copy of it.
 *
 * Run: `pnpm fixtures` (= `tsx scripts/gen-fixtures.ts`). Deterministic: no
 * clock, no network, no database.
 */

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { conceptSlug, slugify } from "../lib/okf/slug";
import { buildOkfConcept } from "../lib/okf/concept";
import { renderCategoryIndex, renderLinkConcept, renderRootIndex } from "../lib/okf/render";
import {
  SOCIAL_RE,
  YOUTUBE_RE,
  extractSlug,
  parseHtmlMetadata,
  truncateDescription,
} from "../agent/parser";
import {
  CONCEPT_CASES,
  HTML_EXTRA,
  HTML_PAGES,
  RENDER_CATEGORIES,
  RENDER_LINKS,
  RENDER_ROOTS,
  SLUG_TITLES,
  SLUG_URLS,
} from "./fixtures/cases";

const ROOT = join(__dirname, "..");
const GENERATOR = "scripts/gen-fixtures.ts";

/**
 * What the text becomes when Node writes it as UTF-8 (a lone surrogate turns
 * into U+FFFD). JSON with lone surrogates cannot be read by serde_json.
 */
function asWritten(text: string): string {
  return Buffer.from(text, "utf8").toString("utf8");
}

function write(name: string, body: Record<string, unknown>): void {
  const path = join(ROOT, "fixtures", name);
  writeFileSync(path, `${JSON.stringify({ generator: GENERATOR, ...body }, null, 2)}\n`);
  console.log(`wrote fixtures/${name}`);
}

function slugs() {
  const slugify_ = SLUG_TITLES.map((input) => ({ input, slug: slugify(input) }));
  const concept = SLUG_TITLES.flatMap((title, i) =>
    [SLUG_URLS[i % SLUG_URLS.length], SLUG_URLS[(i + 3) % SLUG_URLS.length]].map((url) => ({
      title,
      url,
      slug: conceptSlug(title, url),
    })),
  );
  write("slugs.json", { slugify: slugify_, conceptSlug: concept });
}

function concepts() {
  const cases = CONCEPT_CASES.map(({ name, input }) => {
    const result = buildOkfConcept(input);
    if (result.ok) {
      return { name, input, ok: true, concept: result.concept };
    }
    const fields = result.error.issues.map((issue) => issue.path.join("."));
    return { name, input, ok: false, field: fields[0], fields };
  });
  write("concepts.json", { cases });
}

function render() {
  write("render.json", {
    link: RENDER_LINKS.map(({ name, link }) => ({ name, link, text: asWritten(renderLinkConcept(link)) })),
    categoryIndex: RENDER_CATEGORIES.map(({ name, category, links }) => ({
      name,
      category,
      links,
      text: asWritten(renderCategoryIndex(category, links)),
    })),
    rootIndex: RENDER_ROOTS.map((root) => ({
      ...root,
      text: asWritten(renderRootIndex(root.sourceLabel, root.generatedAt, root.populated, root.totalLinks)),
    })),
  });
}

function metadata() {
  const cases = [...HTML_PAGES, ...HTML_EXTRA].map(({ file, url }) => {
    const html = readFileSync(join(ROOT, "fixtures", "html", file), "utf8");
    return { file, url, ...parseHtmlMetadata(html, url) };
  });
  write("metadata.json", { cases });
}

const CATEGORY_SLUGS = ["ai-ml", "technology", "japan", "science", "tools", "books", "design", "geopolitics", "other"];

const AI_REPLIES = [
  '{"slug":"technology"}',
  'Sure! {"slug": "ai-ml"} hope it helps',
  '```json\n{\n  "slug": "japan"\n}\n```',
  '{"slug":"unknown"}',
  "no json here",
  "{bad json}",
  '{"slug": 5}',
  '{"slug": ""}',
  '{"slug": null}',
  '{"a":1} and {"slug":"science"}',
  '{"slug":"tools","slug":"books"}',
  '{"slug":"other"}',
  '{"x":{"slug":"ai-ml"},"slug":"design"}',
  '{"slug":"technology"}}',
  '{"slug":"geopolitics","note":"\\ud800"}',
  '{"slug":"Technology"}',
  '{"slug":" technology"}',
  "",
  "{}",
  '{"slug":["technology"]}',
  '\n\t {"slug":"science"} \n',
  '{"slug":"t\\u0065chnology"}',
];

function categoryReplies() {
  const extract = AI_REPLIES.map((raw) => ({ raw, slug: extractSlug(raw, CATEGORY_SLUGS) }));
  const inputs: (string | null)[] = [
    null,
    "",
    "short",
    "d".repeat(1000),
    "d".repeat(1001),
    "d".repeat(2000),
    "e".repeat(996) + "🚀🚀🚀",
    "e".repeat(997) + "🚀🚀🚀",
    "🚀".repeat(501),
  ];
  const truncate = inputs.map((input) => {
    const output = truncateDescription(input);
    return { input, output: output === null ? null : asWritten(output) };
  });
  write("category-reply.json", { slugs: CATEGORY_SLUGS, extractSlug: extract, truncateDescription: truncate });
}

const ENRICH_URLS = [
  "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
  "https://youtu.be/dQw4w9WgXcQ",
  "https://www.youtube.com/shorts/abc_DEF-123",
  "https://m.youtube.com/watch?v=dQw4w9WgXcQ&t=10",
  "https://music.youtube.com/watch?v=abc",
  "https://www.youtube.com/watch?feature=share&v=abc",
  "https://www.youtube.com/@channel",
  "https://YOUTUBE.com/watch?v=abc",
  "https://www.tiktok.com/@user/video/123",
  "https://www.instagram.com/p/xyz/",
  "https://twitter.com/user/status/1",
  "https://x.com/user/status/1",
  "https://www.facebook.com/page",
  "https://fb.watch/abc/",
  "https://www.netflix.com/title/1",
  "https://www.dropbox.com/s/abc",
  "https://example.com/?ref=youtube.com",
  "https://github.com/rust-lang/rust",
  "https://developers.cloudflare.com/d1/",
  "https://notyoutube.com/watch?v=abc",
];

function enrichment() {
  const cases = ENRICH_URLS.map((url) => ({
    url,
    path: SOCIAL_RE.test(url) ? (YOUTUBE_RE.test(url) ? "youtube" : "social") : "web",
  }));
  write("enrichment.json", { cases });
}

/** The WMO table is private to a Next route file, so read it from source. */
function weather() {
  const source = readFileSync(join(ROOT, "app", "api", "weather", "route.ts"), "utf8");
  const table = source.match(/const WMO[^=]*=\s*(\{[\s\S]*?\n\});/);
  const fallback = source.match(/\?\?\s*(\{ label: "[^"]+", icon: "[^"]+" \})/);
  if (!table || !fallback) {
    throw new Error("WMO table or fallback not found in app/api/weather/route.ts");
  }
  const wmo = new Function(`return ${table[1]};`)() as Record<number, { label: string; icon: string }>;
  const dflt = new Function(`return ${fallback[1]};`)() as { label: string; icon: string };
  const cases = [];
  for (let code = -1; code <= 100; code++) {
    cases.push({ code, ...(wmo[code] ?? dflt) });
  }
  write("weather.json", { cases });
}

slugs();
concepts();
render();
metadata();
categoryReplies();
enrichment();
weather();

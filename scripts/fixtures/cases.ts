/**
 * Inputs for the golden fixtures (`scripts/gen-fixtures.ts`). Only inputs live
 * here; every expected value comes from running today's TypeScript code.
 */

import type { RenderCategory, RenderLink } from "../../lib/okf/render";

const LONG_SENTENCE =
  "The complete and unabridged guide to building reliable distributed systems with Rust, WebAssembly and Cloudflare Workers in 2026";

export const SLUG_TITLES: string[] = [
  "Hello World",
  "Café au lait",
  "Crème brûlée — the 10 best recipes (2026 edition)",
  "Äpfel decomposed",
  "Ｆｕｌｌｗｉｄｔｈ ＴＥＸＴ ０１２",
  "ﬁnancial ﬂow ﬀ",
  "İstanbul İzmir",
  "ℌello ™ Trade™",
  "Ǆemal ǅ ǆ",
  "½ price ① ² ⅻ Ⅻ",
  "Kelvin Å ㏏ ㎏",
  "Ωmega Σίσυφος ΣΑΣ",
  "Ærøskøbing straße Łódź",
  "東京の天気",
  "🚀 Launch 🎉 day",
  "👩‍👩‍👧 family emoji",
  "e᷀x combining supplement",
  "C++ & Rust: \"quoted\" <tags> 'single'",
  "tabs\tand\nnewlines\r\nhere",
  "",
  "   ",
  "---",
  "-leading and trailing-",
  "a".repeat(59) + " b",
  "a".repeat(60) + "-b",
  "a".repeat(58) + "--bc",
  "x".repeat(70),
  LONG_SENTENCE,
  "ÀÁÂÃÄÅ àáâãäå ÇçÑñ ÈÉÊË",
  "Ǳ ǲ ǳ Ǉ ǈ ǉ",
  "Việt Nam Tiếng Việt",
  "Ελληνικά Русский العربية עברית हिन्दी",
  "123 456",
  " nbsp em　ideographic",
];

export const SLUG_URLS: string[] = [
  "https://example.com",
  "https://example.com/a?b=c&d=e#frag",
  "https://www.example.com/path/to/page?utm_source=x#section-2",
  "https://例え.jp/パス?q=値",
  "https://xn--r8jz45g.jp/",
  "",
  "not a url at all",
  "https://example.com/" + "p".repeat(300),
];

type ConceptInput = {
  url: string;
  title: string;
  description?: string | null;
  categorySlug: string;
  tags?: string[];
};

const ok = { url: "https://example.com/a", title: "A title", categorySlug: "technology" };

export const CONCEPT_CASES: { name: string; input: ConceptInput }[] = [
  { name: "minimal", input: ok },
  { name: "with_description", input: { ...ok, description: "Some description." } },
  { name: "null_description", input: { ...ok, description: null } },
  { name: "explicit_tags", input: { ...ok, tags: ["rust", "wasm"] } },
  { name: "empty_tags_default", input: { ...ok, tags: [] } },
  { name: "unicode_title", input: { ...ok, title: "東京の天気 🚀" } },
  { name: "whitespace_title", input: { ...ok, title: "   " } },
  { name: "http_localhost", input: { ...ok, url: "http://localhost:3000/x" } },
  { name: "unicode_url", input: { ...ok, url: "https://example.com/über?q=日本" } },
  { name: "title_500", input: { ...ok, title: "t".repeat(500) } },
  { name: "title_500_utf16_units", input: { ...ok, title: "🚀".repeat(250) } },
  { name: "description_1000", input: { ...ok, description: "d".repeat(1000) } },
  { name: "description_empty", input: { ...ok, description: "" } },
  { name: "bad_url", input: { ...ok, url: "not a url" } },
  { name: "bad_url_space_host", input: { ...ok, url: "https://exa mple.com" } },
  { name: "empty_url", input: { ...ok, url: "" } },
  { name: "mailto_url", input: { ...ok, url: "mailto:someone@example.com" } },
  { name: "javascript_url", input: { ...ok, url: "javascript:alert(1)" } },
  { name: "ftp_url", input: { ...ok, url: "ftp://example.com/file" } },
  { name: "empty_title", input: { ...ok, title: "" } },
  { name: "title_501", input: { ...ok, title: "t".repeat(501) } },
  { name: "title_501_utf16_units", input: { ...ok, title: "🚀".repeat(250) + "t" } },
  { name: "description_1001", input: { ...ok, description: "d".repeat(1001) } },
  { name: "description_1001_utf16_units", input: { ...ok, description: "🚀".repeat(500) + "d" } },
  { name: "empty_category", input: { ...ok, categorySlug: "" } },
  { name: "empty_tag", input: { ...ok, tags: ["ok", ""] } },
  { name: "bad_url_and_empty_title", input: { ...ok, url: "nope", title: "" } },
];

const tech: RenderCategory = { name: "Technology", slug: "technology" };
const japan: RenderCategory = { name: "Japan", slug: "japan" };

const link = (over: Partial<RenderLink>): RenderLink => ({
  url: "https://developers.cloudflare.com/d1/",
  title: "Cloudflare D1",
  description: "Serverless SQL.",
  type: "Link",
  tags: ["technology"],
  slug: "cloudflare-d1-1a2b3c4",
  createdAt: "2026-12-06T01:02:03.456Z",
  category: tech,
  ...over,
});

export const RENDER_LINKS: { name: string; link: RenderLink }[] = [
  { name: "basic", link: link({}) },
  { name: "null_description", link: link({ description: null }) },
  { name: "empty_description", link: link({ description: "" }) },
  {
    name: "escapes",
    link: link({
      title: 'Quote " backslash \\ tab \t nl \n cr \r bs \b ff \f nul \u0000 us \u001f del \u007f ls   ps  ',
      tags: ["a\"b", "c\\d", "東京"],
    }),
  },
  {
    name: "multiline_long_description",
    link: link({
      description: "  First line.\n\n  Second   line with\ttabs.\r\n" + "word ".repeat(60) + "\n",
    }),
  },
  { name: "description_exactly_160", link: link({ description: "y".repeat(160) }) },
  { name: "description_161", link: link({ description: "y".repeat(161) }) },
  { name: "description_cut_before_space", link: link({ description: "z".repeat(158) + " tail words" }) },
  { name: "description_cut_splits_emoji", link: link({ description: "e".repeat(158) + "🚀🚀🚀" }) },
  {
    name: "unicode_whitespace",
    link: link({ description: " ﻿a b　c\u0085d᠎e " }),
  },
  { name: "japanese", link: link({ title: "東京の天気", description: "「晴れ」のち曇り", category: japan, tags: [] }) },
  { name: "other_type", link: link({ type: "Video" }) },
];

export const RENDER_CATEGORIES: { name: string; category: RenderCategory; links: RenderLink[] }[] = [
  { name: "empty", category: tech, links: [] },
  { name: "one", category: tech, links: [link({})] },
  {
    name: "two",
    category: japan,
    links: [link({ category: japan }), link({ title: "東京 [guide]", slug: "guide-abcdef0", category: japan })],
  },
];

export const RENDER_ROOTS: {
  name: string;
  sourceLabel: string;
  generatedAt: string;
  populated: { category: RenderCategory; count: number }[];
  totalLinks: number;
}[] = [
  { name: "empty", sourceLabel: "news.infiniwa.com", generatedAt: "2026-12-06T00:00:00.000Z", populated: [], totalLinks: 0 },
  {
    name: "one",
    sourceLabel: "news.infiniwa.com",
    generatedAt: "2026-12-06T00:00:00.000Z",
    populated: [{ category: tech, count: 1 }],
    totalLinks: 1,
  },
  {
    name: "many",
    sourceLabel: "a local database",
    generatedAt: "2026-12-06T09:30:00.000Z",
    populated: [
      { category: tech, count: 12 },
      { category: japan, count: 1 },
    ],
    totalLinks: 13,
  },
];

/** Saved pages in `fixtures/html/` and the URL each one was "fetched" from. */
export const HTML_PAGES: { file: string; url: string }[] = [
  "og-basic",
  "title-only",
  "name-description",
  "empty-og-description",
  "entities-japanese",
  "name-title-first",
  "svg-titles-in-body",
  "meta-in-body",
  "script-and-comment",
  "uppercase-tags",
  "no-head-tags",
  "quoting-styles",
  "whitespace-og-title",
  "two-titles",
  "title-markup",
  "noscript-meta",
  "crlf",
  "og-content-missing",
  "stray-element-in-head",
  "numeric-refs",
].map((name) => ({ file: `${name}.html`, url: `https://www.example.com/${name}` }));

export const HTML_EXTRA: { file: string; url: string }[] = [
  { file: "no-metadata.html", url: "https://www.example.com/no-metadata" },
  { file: "no-metadata.html", url: "https://blog.example.org:8080/post?id=1" },
  { file: "no-metadata.html", url: "http://[::1]:3000/" },
  { file: "no-metadata.html", url: "https://WWW.Example.COM/Upper" },
  { file: "no-metadata.html", url: "https://www.www.example.com/" },
  { file: "no-metadata.html", url: "not a url" },
  { file: "no-metadata.html", url: "mailto:someone@example.com" },
];

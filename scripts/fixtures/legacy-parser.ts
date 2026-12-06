/**
 * The pure parts of the removed capture bot's `agent/parser.ts` (ticket 04
 * removed the bot), kept verbatim as the reference behaviour of the golden
 * fixtures (`scripts/gen-fixtures.ts`). `crates/bookmarks-core` is tested
 * against what these functions return. Do not change them: they record how
 * the old code behaved.
 */

import * as cheerio from "cheerio";

export const YOUTUBE_RE = /(?:youtube\.com\/(?:watch\?v=|shorts\/)|youtu\.be\/)([A-Za-z0-9_-]+)/;
export const SOCIAL_RE =
  /(?:youtube\.com|youtu\.be|tiktok\.com|instagram\.com|twitter\.com|x\.com|facebook\.com|fb\.watch)/i;

export function extractSlug(raw: string, slugs: string[]): string {
  const match = raw.match(/\{[\s\S]*\}/);
  if (!match) {
    return "other";
  }

  try {
    const data = JSON.parse(match[0]) as { slug?: string };
    return data.slug && slugs.includes(data.slug) ? data.slug : "other";
  } catch {
    return "other";
  }
}

export function domain(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

export function truncateDescription(description?: string | null): string | null {
  if (!description) {
    return null;
  }
  return description.length > 1000 ? `${description.slice(0, 997)}...` : description;
}

/**
 * Pure HTML → metadata step of `scrapeOg` (no I/O): OG/meta title and
 * description, falling back to `<title>` and then the URL's domain.
 */
export function parseHtmlMetadata(html: string, url: string): { title: string; description: string | null } {
  const $ = cheerio.load(html);
  const og = (property: string): string | null =>
    $(`meta[property="og:${property}"], meta[name="${property}"]`).attr("content")?.trim() || null;

  const title = og("title") || $("title").text().trim() || domain(url);
  const description =
    og("description") || $('meta[name="description"]').attr("content")?.trim() || null;

  return { title, description };
}

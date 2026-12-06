/**
 * Screenshots of the ticket 04 pages on the Worker: `/capture` and the
 * bookmarklet's `/save` window (empty, prefilled, already saved, saved) at
 * 1440/768/375 px and at the window's own size (560 × 720), in a dark and a
 * light theme; plus the admin in every theme (its links table became cards
 * below 900 px), with the same names as `capture.ts`.
 *
 *   tsx scripts/screenshots/capture-save.ts <base-url> <out-dir>
 *
 * Needs a fresh local D1 with the screenshot data (see DIFF.md): the admin
 * is shot first, then every "saved" shot adds one link.
 */

import { mkdirSync } from "node:fs";
import { chromium, type Browser, type BrowserContext, type Page } from "playwright";
import { DEFAULT_THEME, OUT, THEMES, WIDTHS, cleanUp, login, newContext, open, settle, shot } from "./shared";

/** One dark and one light theme for the new pages. */
const PAGE_THEMES = [DEFAULT_THEME, "solarized-light"];
/** The bookmarklet's window: `width=560,height=720`. */
const POPUP = 560;
const POPUP_HEIGHT = 720;

const ARTICLE = {
  url: "https://blog.example.com/edge-databases",
  title: "Edge databases: what D1 changes for small apps",
  description:
    "A field report on running SQLite at the edge: latency, limits, and the migration path from Postgres.",
};
/** A link of the screenshot data (scripts/screenshots/seed.sql). */
const KNOWN = { url: "https://doc.rust-lang.org/book/", title: "The Rust Programming Language" };

function saveQuery(link: { url: string; title: string; description?: string }): string {
  return `/save?${new URLSearchParams({ description: "", ...link }).toString()}`;
}

async function signedIn(browser: Browser, width: number, theme: string): Promise<BrowserContext> {
  const height = width === POPUP ? POPUP_HEIGHT : undefined;
  const context = await newContext(browser, width, theme, height);
  await login(context, "worker");
  return context;
}

async function adminShots(browser: Browser, width: number, theme: string): Promise<void> {
  const context = await signedIn(browser, width, theme);
  const page = await open(context, "/admin");
  const tag = `${theme}-${width}`;
  await shot(page, `admin-${tag}`);
  if (theme === DEFAULT_THEME) await shot(page, `admin-full-${tag}`, true);
  await context.close();
}

async function captureShots(context: BrowserContext, tag: string): Promise<void> {
  const page = await open(context, "/capture");
  await shot(page, `capture-${tag}`);
  await page.locator("details.capture-details summary").click();
  await settle(page);
  await shot(page, `capture-full-${tag}`, true);
  await page.close();
}

async function saveShots(context: BrowserContext, tag: string): Promise<void> {
  const empty = await open(context, "/save");
  await shot(empty, `save-empty-${tag}`);
  await empty.close();

  const known = await open(context, saveQuery(KNOWN));
  await shot(known, `save-existing-${tag}`);
  await known.close();

  const prefilled = await open(context, saveQuery(ARTICLE));
  await shot(prefilled, `save-prefilled-${tag}`);
  // A new URL per shot, so each one is "Saved", not "Updated".
  await prefilled.fill("#save-url", `${ARTICLE.url}?shot=${tag}`);
  await submit(prefilled);
  await shot(prefilled, `save-done-${tag}`);
  await prefilled.close();
}

async function submit(page: Page): Promise<void> {
  await Promise.all([page.waitForURL("**/save"), page.click("button[type=submit]")]);
  await page.waitForLoadState("networkidle");
  await settle(page);
}

async function main(): Promise<void> {
  mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  const widths = Object.keys(WIDTHS).map(Number);
  try {
    for (const width of widths) {
      for (const theme of THEMES) await adminShots(browser, width, theme);
    }
    console.log("captured the admin");
    for (const width of [...widths, POPUP]) {
      for (const theme of PAGE_THEMES) {
        const context = await signedIn(browser, width, theme);
        const tag = `${theme}-${width}`;
        if (width !== POPUP) await captureShots(context, tag);
        await saveShots(context, tag);
        await context.close();
      }
      console.log(`captured ${width}px`);
    }
  } finally {
    await browser.close();
    cleanUp();
  }
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});

/**
 * Screenshots of the ticket 09 page `/agents` ("Use with your AI") at
 * 1440/768/375 px in a dark and a light theme (viewport and full page),
 * plus the board in the same themes (its footer gained the /agents link).
 * Also checks that nothing on `/agents` is wider than the viewport.
 *
 *   tsx scripts/screenshots/capture-agents.ts <base-url> <out-dir>
 *
 * Public pages only: no sign-in needed. Same helpers as `capture.ts`.
 */

import { mkdirSync } from "node:fs";
import { chromium, type Page } from "playwright";
import { DEFAULT_THEME, OUT, WIDTHS, cleanUp, newContext, open, shot } from "./shared";

/** One dark and one light theme, like the ticket 04 pages. */
const PAGE_THEMES = [DEFAULT_THEME, "solarized-light"];

/** Elements whose right edge passes the viewport (a sideways scroll). */
async function overflow(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    const out: string[] = [];
    for (const el of Array.from(document.querySelectorAll<HTMLElement>("body *"))) {
      const box = el.getBoundingClientRect();
      if (box.width === 0 || box.right <= width + 0.5) continue;
      // A box that scrolls its own content sideways is fine.
      if (el.closest(".capture-code-scroll") && !el.classList.contains("capture-code-scroll")) continue;
      out.push(`${el.tagName.toLowerCase()}.${el.className} right=${Math.round(box.right)}`);
    }
    return out;
  });
}

async function main(): Promise<void> {
  mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  const problems: string[] = [];
  try {
    for (const width of Object.keys(WIDTHS).map(Number)) {
      for (const theme of PAGE_THEMES) {
        const context = await newContext(browser, width, theme);
        const tag = `${theme}-${width}`;
        const page = await open(context, "/agents");
        await shot(page, `agents-${tag}`);
        await shot(page, `agents-full-${tag}`, true);
        for (const p of await overflow(page)) problems.push(`${tag}: ${p}`);
        await page.close();
        const board = await open(context, "/");
        await shot(board, `board-footer-${tag}`, true);
        await board.close();
        await context.close();
      }
      console.log(`captured ${width}px`);
    }
  } finally {
    await browser.close();
    cleanUp();
  }
  if (problems.length > 0) {
    console.error(`wider than the viewport:\n${problems.join("\n")}`);
    process.exit(1);
  }
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});

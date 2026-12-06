/**
 * What the screenshot scripts share (`capture.ts`, ticket 03; `capture-save.ts`,
 * ticket 04): the arguments, themes and widths, a browser context with the
 * mocked APIs, sign-in, stable page loads, and lossless WebP output.
 *
 * Both scripts take `<base-url> <out-dir>` as their first two arguments.
 */

import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Browser, BrowserContext, Page } from "playwright";

export const [, , BASE = "http://localhost:3311", OUT = "docs/rust-agent/screenshots/before"] = process.argv;

export const THEMES = [
  "mobayilo", "vesper", "catppuccin", "tokyo-night", "gruvbox", "nord", "osaka-jade",
  "catppuccin-latte", "solarized-light", "rose-pine-dawn",
];
export const DEFAULT_THEME = "mobayilo";
/** Viewport width → height. */
export const WIDTHS: Record<number, number> = { 1440: 900, 768: 1024, 375: 812 };

const TMP = mkdtempSync(join(tmpdir(), "bookmarks-shots-"));
const NOW = new Date("2026-12-06T09:41:00+09:00");
const WEATHER = { temperature: 12, label: "partly cloudy", icon: "⛅", city: "Tokyo" };
const COUNTRIES = [
  { name: "Japan", iso2: "JP" },
  { name: "Rwanda", iso2: "RW" },
];
const ADMIN_PASSWORD = process.env.ADMIN_PASSWORD ?? "screenshot-password-123";

/** A dark-scheme context at `width` with `theme` stored and the APIs mocked. */
export async function newContext(
  browser: Browser,
  width: number,
  theme: string,
  height = WIDTHS[width],
): Promise<BrowserContext> {
  const context = await browser.newContext({
    viewport: { width, height },
    deviceScaleFactor: 1,
    timezoneId: "Asia/Tokyo",
    locale: "en-US",
    colorScheme: "dark",
  });
  await context.addInitScript((t: string) => {
    window.localStorage.setItem("bookmarks-theme", t);
  }, theme);
  await context.route("**/api/weather**", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(WEATHER) }),
  );
  await context.route("**/api/location**", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(COUNTRIES) }),
  );
  return context;
}

/** Session cookies of one sign-in, reused: sign-in attempts are rate limited. */
let sessionCookies: Awaited<ReturnType<BrowserContext["cookies"]>> | null = null;

/** Sign in once (Next.js admin API, or the Worker's password form) and reuse it. */
export async function login(context: BrowserContext, mode: "next" | "worker"): Promise<void> {
  if (sessionCookies) {
    await context.addCookies(sessionCookies);
    return;
  }
  if (mode === "next") {
    const res = await context.request.post(`${BASE}/api/admin/login`, {
      data: { password: ADMIN_PASSWORD },
    });
    if (!res.ok()) throw new Error(`admin login failed: ${res.status()}`);
  } else {
    // The Worker: the real sign-in form (ADMIN_PASSWORD, no email provider).
    const page = await context.newPage();
    await page.goto(`${BASE}/login?next=%2Fadmin`);
    await page.fill("#password", ADMIN_PASSWORD);
    await Promise.all([page.waitForURL(`${BASE}/admin`), page.click("text=Sign in with password")]);
    await page.close();
  }
  sessionCookies = await context.cookies();
}

/** Open `path` with the clock at 09:41 and everything settled. */
export async function open(context: BrowserContext, path: string): Promise<Page> {
  const page = await context.newPage();
  // Load at the real time: Next.js renders the badge's clock on the server,
  // and a different browser time is a hydration error that re-renders
  // <html> with the default theme. Then move the clock to NOW and let the
  // badge's 30 s tick show it.
  await page.clock.install({ time: new Date() });
  await page.goto(`${BASE}${path}`, { waitUntil: "networkidle" });
  await page.clock.setSystemTime(NOW);
  await page.clock.runFor(31_000);
  await settle(page);
  return page;
}

export async function settle(page: Page): Promise<void> {
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.mouse.move(0, 0);
  // Let the weather badge render and transitions (140 ms) finish.
  await page.waitForTimeout(250);
}

/** A PNG in a temp dir, stored as lossless WebP (pixel-exact, ~60 % smaller). */
export async function shot(page: Page, name: string, fullPage = false): Promise<void> {
  const png = join(TMP, `${name}.png`);
  await page.screenshot({ path: png, fullPage, animations: "disabled" });
  execFileSync("cwebp", ["-quiet", "-lossless", "-z", "9", png, "-o", join(OUT, `${name}.webp`)]);
  rmSync(png);
}

/** Remove the temp dir (call once, at the end). */
export function cleanUp(): void {
  rmSync(TMP, { recursive: true, force: true });
}

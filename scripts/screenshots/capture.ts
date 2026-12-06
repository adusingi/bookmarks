/**
 * Screenshots of the board and the admin (ticket 03): every theme at 1440,
 * 768 and 375 px, viewport-only, plus full-page and interaction shots for
 * the default theme. The same script captures the Next.js app ("before")
 * and the Worker ("after"), so the PNGs can be diffed pixel by pixel.
 *
 *   tsx scripts/screenshots/capture.ts <base-url> <out-dir> <admin: next|worker>
 *
 * The Worker needs ADMIN_PASSWORD set (12+ characters, no email provider).
 *
 * Output: lossless WebP (needs `cwebp`). Stable output: a fixed clock
 * (09:41 in Asia/Tokyo), a mocked weather API,
 * mocked location lists, no geolocation, fonts loaded before each shot.
 */

import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, type Browser, type BrowserContext, type Page } from "playwright";

const [, , BASE = "http://localhost:3311", OUT = "docs/rust-agent/screenshots/before", ADMIN = "next"] =
  process.argv;

const THEMES = [
  "mobayilo", "vesper", "catppuccin", "tokyo-night", "gruvbox", "nord", "osaka-jade",
  "catppuccin-latte", "solarized-light", "rose-pine-dawn",
];
const DEFAULT_THEME = "mobayilo";
const WIDTHS: Record<number, number> = { 1440: 900, 768: 1024, 375: 812 };
const TMP = mkdtempSync(join(tmpdir(), "bookmarks-shots-"));
const NOW = new Date("2026-12-06T09:41:00+09:00");
const WEATHER = { temperature: 12, label: "partly cloudy", icon: "⛅", city: "Tokyo" };
const COUNTRIES = [
  { name: "Japan", iso2: "JP" },
  { name: "Rwanda", iso2: "RW" },
];
const REDIRECT = "https://client.example/callback";
let clientId = "";
const ADMIN_PASSWORD = process.env.ADMIN_PASSWORD ?? "screenshot-password-123";

async function newContext(browser: Browser, width: number, theme: string): Promise<BrowserContext> {
  const context = await browser.newContext({
    viewport: { width, height: WIDTHS[width] },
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

async function login(context: BrowserContext): Promise<void> {
  if (sessionCookies) {
    await context.addCookies(sessionCookies);
    return;
  }
  await signIn(context);
  sessionCookies = await context.cookies();
}

async function signIn(context: BrowserContext): Promise<void> {
  if (ADMIN === "next") {
    const res = await context.request.post(`${BASE}/api/admin/login`, {
      data: { password: ADMIN_PASSWORD },
    });
    if (!res.ok()) throw new Error(`admin login failed: ${res.status()}`);
    return;
  }
  // The Worker: the real sign-in form (ADMIN_PASSWORD, no email provider).
  const page = await context.newPage();
  await page.goto(`${BASE}/login?next=%2Fadmin`);
  await page.fill("#password", ADMIN_PASSWORD);
  await Promise.all([page.waitForURL(`${BASE}/admin`), page.click("text=Sign in with password")]);
  await page.close();
}

async function open(context: BrowserContext, path: string): Promise<Page> {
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

async function settle(page: Page): Promise<void> {
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.mouse.move(0, 0);
  // Let the weather badge render and transitions (140 ms) finish.
  await page.waitForTimeout(250);
}

/** A PNG in a temp dir, stored as lossless WebP (pixel-exact, ~60 % smaller). */
async function shot(page: Page, name: string, fullPage = false): Promise<void> {
  const png = join(TMP, `${name}.png`);
  await page.screenshot({ path: png, fullPage, animations: "disabled" });
  execFileSync("cwebp", ["-quiet", "-lossless", "-z", "9", png, "-o", join(OUT, `${name}.webp`)]);
  rmSync(png);
}

async function clickFilter(page: Page, label: string): Promise<void> {
  await page.locator(".filter-button", { hasText: label }).first().click();
  await settle(page);
}

async function boardShots(browser: Browser, width: number, theme: string): Promise<void> {
  const context = await newContext(browser, width, theme);
  const tag = `${theme}-${width}`;
  const page = await open(context, "/");
  await shot(page, `board-${tag}`);
  const isDefault = theme === DEFAULT_THEME;
  if (isDefault) await shot(page, `board-full-${tag}`, true);

  if (width <= 880) {
    // The filter menu starts open on small screens; the toggle closes it.
    await page.locator(".sidebar-toggle").click();
    await settle(page);
    await shot(page, `menu-closed-${tag}`);
    await page.locator(".sidebar-toggle").click();
    await settle(page);
  }

  if (isDefault) {
    await page.locator(".filter-button--more").click();
    await settle(page);
    await shot(page, `filters-more-${tag}`);
  }

  await clickFilter(page, "AI & ML");
  await shot(page, `filtered-${tag}`);

  if (isDefault) {
    await page.locator(".theme-trigger").click();
    await settle(page);
    await shot(page, `theme-panel-${tag}`);
    await page.keyboard.press("Escape");
    await settle(page);
    await page.locator(".weather-badge-btn").click();
    await settle(page);
    await shot(page, `location-picker-${tag}`);
  }
  await context.close();
}

async function adminShots(browser: Browser, width: number, theme: string): Promise<void> {
  const context = await newContext(browser, width, theme);
  await login(context);
  const page = await open(context, "/admin");
  const tag = `${theme}-${width}`;
  await shot(page, `admin-${tag}`);
  if (theme === DEFAULT_THEME) await shot(page, `admin-full-${tag}`, true);
  await context.close();
}

/** The Worker's sign-in page (new in ticket 05; no "before"). */
async function loginShots(browser: Browser, width: number, theme: string): Promise<void> {
  const context = await newContext(browser, width, theme);
  const page = await open(context, "/login?next=%2Fadmin");
  await shot(page, `login-${theme}-${width}`);
  await context.close();
}

/** The Worker's agent-access and OAuth consent pages (ticket 06; no "before"). */
async function agentShots(browser: Browser, width: number, theme: string): Promise<void> {
  const context = await newContext(browser, width, theme);
  await login(context);
  const consent = await open(context, `/oauth/authorize?${await authorizeQuery(context)}`);
  await shot(consent, `consent-${theme}-${width}`);
  await connectApp(context, consent);
  const page = await open(context, "/admin/tokens");
  await page.fill("#name", `Shortcut ${width}`);
  await Promise.all([page.waitForLoadState("networkidle"), page.click("text=Create token")]);
  await settle(page);
  await shot(page, `tokens-${theme}-${width}`);
  await shot(page, `tokens-full-${theme}-${width}`, true);
  await context.close();
}

/** Register an OAuth client (RFC 7591) and build its authorization request. */
async function authorizeQuery(context: BrowserContext): Promise<string> {
  const reg = await context.request.post(`${BASE}/oauth/register`, {
    data: {
      client_name: "Example Agent",
      redirect_uris: [REDIRECT],
      token_endpoint_auth_method: "none",
      grant_types: ["authorization_code", "refresh_token"],
    },
  });
  clientId = String(((await reg.json()) as { client_id?: string }).client_id);
  return new URLSearchParams({
    response_type: "code",
    client_id: clientId,
    redirect_uri: REDIRECT,
    code_challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
    code_challenge_method: "S256",
    scope: "read write",
    state: "xyz",
    resource: `${BASE}/mcp`,
  }).toString();
}

/**
 * Send the consent form with "Allow" (as the page would; Playwright cannot
 * route the cross-site redirect) and exchange the code with the RFC 7636
 * example verifier: the owner then has one connected app.
 */
async function connectApp(context: BrowserContext, consent: Page): Promise<void> {
  const form = await consent.$$eval("form.auth-form input[type=hidden]", (inputs) =>
    Object.fromEntries(inputs.map((i) => [(i as HTMLInputElement).name, (i as HTMLInputElement).value])),
  );
  const allow = await context.request.post(`${BASE}/oauth/authorize`, {
    form: { ...form, decision: "allow" },
    maxRedirects: 0,
  });
  const code = new URL(allow.headers()["location"] ?? REDIRECT).searchParams.get("code") ?? "";
  const res = await context.request.post(`${BASE}/oauth/token`, {
    form: {
      grant_type: "authorization_code",
      code,
      redirect_uri: REDIRECT,
      client_id: clientId,
      code_verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
      resource: `${BASE}/mcp`,
    },
  });
  if (!res.ok()) throw new Error(`token exchange failed: ${res.status()} ${await res.text()}`);
}

async function main(): Promise<void> {
  mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  try {
    for (const width of Object.keys(WIDTHS).map(Number)) {
      for (const theme of THEMES) {
        await boardShots(browser, width, theme);
        await adminShots(browser, width, theme);
        if (ADMIN === "worker" && (theme === DEFAULT_THEME || theme === "solarized-light")) {
          await loginShots(browser, width, theme);
          await agentShots(browser, width, theme);
        }
      }
      console.log(`captured ${width}px`);
    }
  } finally {
    await browser.close();
    rmSync(TMP, { recursive: true, force: true });
  }
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});

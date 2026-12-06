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
 * mocked location lists, no geolocation, fonts loaded before each shot
 * (helpers in `shared.ts`). `capture-save.ts` shoots the ticket 04 pages.
 */

import { mkdirSync } from "node:fs";
import { chromium, type Browser, type BrowserContext, type Page } from "playwright";
import {
  BASE,
  DEFAULT_THEME,
  OUT,
  THEMES,
  WIDTHS,
  cleanUp,
  login as signIn,
  newContext,
  open,
  settle,
  shot,
} from "./shared";

const ADMIN = process.argv[4] === "worker" ? "worker" : "next";
const REDIRECT = "https://client.example/callback";
let clientId = "";

async function login(context: BrowserContext): Promise<void> {
  await signIn(context, ADMIN);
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
    cleanUp();
  }
}

main().catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});

/**
 * The bookmarklet on a strict-CSP page, in Chromium, Firefox and WebKit
 * (ticket 04). For each engine:
 *
 * 1. Sign in to the Worker (ADMIN_PASSWORD form) and read the bookmarklet
 *    from `/capture` (the real `javascript:` link).
 * 2. Open a local article page served with
 *    `Content-Security-Policy: default-src 'none'; script-src 'none'` and
 *    check that the page's own inline script is blocked.
 * 3. Run the bookmarklet. A browser runs a `javascript:` bookmark outside
 *    the page's CSP; Playwright cannot click the bookmarks bar, so the
 *    script (the percent-decoded link, as the browser runs it) is run
 *    with `page.evaluate`, which is also outside the page's CSP.
 * 4. The popup must open `/save?url=&title=&description=` with the page's
 *    URL, title and meta description, and show them in the form.
 * 5. Press Save: the popup must say "Saved" and close itself.
 *
 *   tsx scripts/screenshots/bookmarklet-check.ts <base-url>
 *
 * Prints one line per engine and exits 1 when one fails.
 */

import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { chromium, firefox, webkit, type BrowserType } from "playwright";
import { BASE, login } from "./shared";

const TITLE = "Strict CSP article — “quotes” & ünïcode 😀";
const DESCRIPTION = "A page that allows no script at all.";
const CSP = "default-src 'none'; script-src 'none'; style-src 'none'";

function articleServer(): Promise<Server> {
  const html = `<!DOCTYPE html><html><head><meta charset="utf-8"><title>${TITLE}</title>
<meta name="Description" content="${DESCRIPTION}"></head>
<body><p id="marker">static</p><script>document.getElementById("marker").textContent = "script ran";</script></body></html>`;
  const server = createServer((_, res) => {
    res.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-security-policy": CSP });
    res.end(html);
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

async function check(engine: BrowserType, articleUrl: string): Promise<string> {
  const browser = await engine.launch();
  try {
    const context = await browser.newContext();
    await login(context, "worker");
    // WebKit does not send `Secure` cookies to http://127.0.0.1 (Chromium
    // and Firefox treat it as a secure context). Production is https, so
    // for this local run the session cookie is stored without the flag.
    const cookies = await context.cookies();
    await context.clearCookies();
    await context.addCookies(cookies.map((c) => ({ ...c, secure: false })));
    const capture = await context.newPage();
    await capture.goto(`${BASE}/capture`);
    const href = (await capture.getAttribute("[data-bookmarklet]", "href")) ?? "";
    if (!href.startsWith("javascript:")) throw new Error("no bookmarklet on /capture");
    const source = decodeURIComponent(href.slice("javascript:".length));

    const page = await context.newPage();
    const url = `${articleUrl}?engine=${engine.name()}`;
    await page.goto(url);
    if ((await page.textContent("#marker")) !== "static") throw new Error("the page's CSP did not block its script");

    const [popup] = await Promise.all([page.waitForEvent("popup"), page.evaluate(source)]);
    await popup.waitForLoadState("networkidle");
    const opened = new URL(popup.url());
    const want = { url, title: TITLE, description: DESCRIPTION };
    for (const [name, value] of Object.entries(want)) {
      if (opened.searchParams.get(name) !== value) throw new Error(`query ${name}: ${opened.searchParams.get(name)}`);
    }
    if (opened.pathname !== "/save") throw new Error(`popup path ${opened.pathname}`);
    if ((await popup.inputValue("#save-url")) !== url) throw new Error("URL field");
    if ((await popup.inputValue("#save-title")) !== TITLE) throw new Error("title field");

    const closed = popup.waitForEvent("close", { timeout: 10_000 });
    await popup.click("button[type=submit]");
    await popup.waitForSelector("[data-save-done]");
    await closed;
    return "pass (popup opened with the right query, saved, closed itself)";
  } finally {
    await browser.close();
  }
}

async function main(): Promise<void> {
  const server = await articleServer();
  const { port } = server.address() as AddressInfo;
  const articleUrl = `http://127.0.0.1:${port}/article`;
  let failed = false;
  try {
    for (const engine of [chromium, firefox, webkit]) {
      try {
        console.log(`${engine.name()}: ${await check(engine, articleUrl)}`);
      } catch (error) {
        failed = true;
        console.log(`${engine.name()}: FAIL ${error instanceof Error ? error.message : String(error)}`);
      }
    }
  } finally {
    server.close();
  }
  if (failed) process.exit(1);
}

void main();

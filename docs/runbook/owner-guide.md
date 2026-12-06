---
type: Runbook
title: "Owner guide — the last steps after the move"
description: Step-by-step for the owner of bookmarks.mobayilo.com — sign in, connect Claude, set up the iPhone Shortcut and the desktop bookmarklet, and make the two Cloudflare API tokens.
timestamp: 2026-12-06T17:02:54+09:00
---

# Owner guide — the last steps after the move

Part of [the RUNBOOK](../RUNBOOK.md). Do the steps in this order: each one needs the one
before it. Every step takes a few minutes.

## 1. Sign in (needed for every other step)

1. Open https://bookmarks.mobayilo.com/login.
2. Type `aimabled@gmail.com` and press **Email me a sign-in link**.
3. Open the email from `noreply@mobayilo.com` **within 15 minutes** and click the link.
   (The link works once. If it is too late, ask for a new one.)
4. Press **Sign in**. You are now on the admin page. The session lasts 14 days.

## 2. Connect Claude (claude.ai, Pro or Max)

1. In claude.ai, open **Customize → Connectors**.
2. Click **+ Add → Add custom connector**.
3. Paste `https://bookmarks.mobayilo.com/mcp` and click **Continue**.
4. Under **Sign-in method**, keep **OAuth with Claude's OAuth client (CIMD)**. Click **Add**.
5. In a chat, click **+ → Connectors** and turn **Bookmarks** on.
6. Ask: "Search my bookmarks for Africa." Reads work without sign-in.
7. Ask: "Save https://example.com/ to my bookmarks." Claude opens a Bookmarks window.
   Sign in (step 1) if it asks, then press **Allow**. The save then works.
8. Check: the link is on https://bookmarks.mobayilo.com. Delete it in the admin if you want.

Claude Code instead: `claude mcp add --transport http bookmarks https://bookmarks.mobayilo.com/mcp`,
then type `/mcp` and choose **Authenticate**.

## 3. iPhone Shortcut (save from the Share Sheet)

**Make a token (on a computer or the phone):**
1. Sign in (step 1), then open https://bookmarks.mobayilo.com/admin/tokens.
2. Name: `iPhone Shortcut`. Scope: **write**. Expires: your choice. Press **Create token**.
3. Copy the token (it starts with `bkm_`). It is shown only once.

**Build the Shortcut (on the iPhone, about two minutes):**
1. Open the **Shortcuts** app, tap **+**, name it `Save to Bookmarks`.
2. Tap **ⓘ** and turn on **Show in Share Sheet**.
3. In the first line ("Receive … from Share Sheet"), choose **URLs**, **Safari web pages** and
   **Text**. For "If there's no input", choose **Get Clipboard**.
4. Add **Get URLs from Input** (input: Shortcut Input), then **Get Item from List** (First Item).
5. Add **Get Contents of URL** with the URL `https://bookmarks.mobayilo.com/api/v1/bookmarks`.
   Tap **Show More**:
   - Method: **POST**
   - Headers: `Authorization` = `Bearer bkm_…` (your token) and `X-Bookmarks-Surface` = `shortcut`
   - Request Body: **JSON**, one Text field `url` = **Item from List**
6. Add **Get Dictionary Value**: Value for `data.bookmark.title` in Contents of URL.
7. Add **If** Dictionary Value **has any value**: **Show Notification** "Saved: Dictionary Value";
   **Otherwise**: **Show Result** Contents of URL.

**Test:** in Safari, open a page, tap **Share → Save to Bookmarks**. Do the same in the X app.
A notification says "Saved: …". The AI picks the category.

**Share it (optional):** in Shortcuts, long-press the Shortcut → **Share → Copy iCloud Link**.
Send the link to Claude: it goes on https://bookmarks.mobayilo.com/capture for others.

## 4. Desktop bookmarklet (save from the browser)

1. Sign in (step 1), then open https://bookmarks.mobayilo.com/capture.
2. Show the bookmarks bar (`⌘ Shift B` in Chrome or Brave).
3. Drag the **+ Save to Bookmarks** button to the bar.
4. On a page you want to keep, click it. A small window opens; press **Save**.

## 5. Cloudflare API token for GitHub deploys

Without it, a push to `main` runs the checks but skips the deploy (a yellow warning).

1. Open https://dash.cloudflare.com/profile/api-tokens and click **Create Token**.
2. Use the template **Edit Cloudflare Workers** → **Use template**.
3. Add two permissions with **+ Add more**:
   - **Account** → **D1** → **Edit**
   - **Zone** → **Workers Routes** → **Edit**
4. Account Resources: **Include → Aimabled@gmail.com's Account**.
   Zone Resources: **Include → Specific zone → mobayilo.com**.
5. **Continue to summary → Create Token**. Copy the token (shown only once).
6. In a terminal in the repo: `gh secret set CLOUDFLARE_API_TOKEN` and paste the token.
7. Check: push any commit to `main`, open GitHub **Actions → Deploy**; the **Deploy production**
   job runs `wrangler deploy` (no yellow warning).

## 6. Cloudflare API token for usage numbers (optional)

1. On the same page, **Create Token → Create Custom Token**.
2. Name `bookmarks analytics read`. Permission: **Account → Account Analytics → Read**.
   Account Resources: your account. **Create Token**, copy it.
3. Keep it in your password manager. Run the queries in
   [distribution.md, "Usage metrics"](distribution.md) with it.

## 7. Launch posts (optional)

The texts are in [`docs/marketing/`](../marketing/index.md); the screenshots from production are
in [`docs/marketing/launch/`](../marketing/launch/). Post them when you want.

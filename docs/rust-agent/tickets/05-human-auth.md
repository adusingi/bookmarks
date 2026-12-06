---
type: Ticket
title: "05 — Human auth: magic link, Google, password fallback"
description: Owner login by magic link to OWNER_EMAIL over the ZeptoMail HTTP API, optional Google OAuth, and ADMIN_PASSWORD only when no email provider is set.
ticket_type: feature
status: done
blocked_by: [02]
branch: feat/human-auth
timestamp: 2026-12-06T17:02:54+09:00
---

# 05 — Human auth: magic link, Google, password fallback

Part of [the map](/docs/rust-agent/map.md) (D3, D5).

## Scope

- `/login`: email field. Only `OWNER_EMAIL` gets a link; every address gets the same answer
  (no account probing). Token: random 32 bytes, stored hashed in D1, single use, 15 min.
- Email over `POST https://api.zeptomail.com/v1.1/email` with `ZEPTOMAIL_SEND_MAIL_TOKEN`
  (pattern: `academy-mobayilo/lib/email.ts`). Dev: log the link (or Mailpit) when no token is set.
- "Continue with Google" shown only when `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` are set;
  accept only a verified `OWNER_EMAIL`. PKCE + state.
- `ADMIN_PASSWORD` login only when no email provider is configured; constant-time compare.
- Sessions in D1 (random id, hashed, `HttpOnly; Secure; SameSite=Lax`, 14 days, logout revokes).
  CSRF tokens for every form POST. Rate limit on `/login` and token use.
- Replace the dev `OwnerAuth` session part from 02; add a recovery note to the RUNBOOK
  (how to get in if email fails: `wrangler secret put ADMIN_PASSWORD` + unset the email token).

## Done when

- [x] Tests: token single use and expiry, wrong email gets the same reply, Google with an unverified or other email refused
- [x] Magic link received in a real inbox from `noreply@mobayilo.com` (owner confirmed 2026-12-06, production)
- [x] Admin and `/save` refuse requests without a session; logout works (the guard `auth::page_owner` + `auth::login_redirect` is tested; the `/admin` and `/save` pages call it in tickets 03 and 04)
- [x] `cargo` checks green

## Decisions (worker, 2026-12-06)

- **Confirm step for the magic link.** `GET /login/email?token=…` shows a
  "Sign in" button; only the `POST` uses the token. Mail scanners that open
  links cannot use it up, and no `GET` has a side effect (as in D8).
- **Same reply, same time.** Every address gets a 303 to `/login?sent=1`. The
  ZeptoMail call runs in `waitUntil` (new `Host::fetch_in_background`), so the
  owner's request is not slower. Only the D1 insert of the token differs.
- **CSRF.** Session CSRF token = SHA-256("bookmarks-csrf\0" + session id):
  no storage, stable for the session. Pre-session forms use a double-submit
  cookie `bookmarks_login_csrf` (`Path=/login`, `SameSite=Strict`). A cookie
  write without it is 403 `csrf_invalid` (new `ErrorKind::Forbidden` in
  `bookmarks-tools`; OpenAPI lists 403 on write tools).
- **Google.** PKCE S256 + `state` + `nonce` (Google lists `nonce` as
  required). The state is single use (D1, 10 min) and bound to the browser by
  the cookie `bookmarks_google_state`. The ID token comes from the token
  endpoint over TLS, so its signature is not checked again (OIDC Core
  3.1.3.7); `iss`, `aud`, `exp`, `nonce`, `email_verified` (bool or
  `"true"`) and `email` are.
- **Password fallback** only while `ZEPTOMAIL_SEND_MAIL_TOKEN` is unset, and
  only with 12+ characters. Constant time: both sides are hashed, then
  compared.
- **Rate limit.** New binding `AUTH_RATE_LIMITER` (5 per 60 s per IP,
  `namespace_id` 1003, owner confirms before deploy) on sign-in `POST`s, the
  Google routes and magic-link use; new `Host::rate_limit_auth`.
- **No dev Mailpit.** With no ZeptoMail token the link is written to the
  Worker log (also in production: only the account owner reads it).
- **Cookie names** have no `__Host-` prefix, so local `http://localhost`
  works in every browser; `Secure`, `Path=/` and no `Domain` give the same
  scope.
- **Rust 1.88** (`rust-version`): askama 0.16 needs it. Clippy then asks for
  let-chains; three old nested `if`s were collapsed.
- **Login page** `templates/login.html`: plain HTML with the board's class
  names and `auth-*` classes, no CSS of its own; ticket 03 styles it.

## Follow-ups for ticket 06

- Replace the `DEV_OWNER_TOKEN` bearer in `OwnerAuth::bearer` with personal
  access tokens (hashed in D1, scopes); keep the cookie branch as it is.
- MCP OAuth 2.1: the authorization endpoint can reuse `auth::page_owner` +
  `auth::login_redirect` for the owner's consent page, and `crypto`
  (`random_token`, `hash_hex`, `sha256_b64url`) for codes and PKCE.
- Admin UI to list and revoke sessions (the `sessions` table has `method`,
  `created_at`, `revoked_at`).


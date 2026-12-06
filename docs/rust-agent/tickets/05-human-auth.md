---
type: Ticket
title: "05 — Human auth: magic link, Google, password fallback"
description: Owner login by magic link to OWNER_EMAIL over the ZeptoMail HTTP API, optional Google OAuth, and ADMIN_PASSWORD only when no email provider is set.
ticket_type: feature
status: todo
blocked_by: [02]
branch: feat/human-auth
timestamp: 2026-12-06T10:16:05+09:00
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

- [ ] Tests: token single use and expiry, wrong email gets the same reply, Google with an unverified or other email refused
- [ ] Magic link received in a real inbox from `noreply@mobayilo.com` (owner checks)
- [ ] Admin and `/save` refuse requests without a session; logout works
- [ ] `cargo` checks green

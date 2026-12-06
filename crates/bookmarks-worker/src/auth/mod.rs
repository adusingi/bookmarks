//! Owner auth (map decisions D3, D5; ticket 05).
//!
//! # How the owner signs in
//!
//! - Magic link to `OWNER_EMAIL` over the ZeptoMail HTTP API (`/login`);
//!   with no `ZEPTOMAIL_SEND_MAIL_TOKEN` the link goes to the Worker log.
//! - "Continue with Google" when `GOOGLE_CLIENT_ID` and
//!   `GOOGLE_CLIENT_SECRET` are set: PKCE S256, state, nonce, and only a
//!   verified `OWNER_EMAIL`.
//! - `ADMIN_PASSWORD` only when no email provider is set (recovery).
//!
//! A sign-in makes a 14-day session in D1 (only its SHA-256 is stored);
//! the cookie `bookmarks_session` is `HttpOnly; Secure; SameSite=Lax;
//! Path=/`. `POST /logout` revokes it.
//!
//! # Contract for pages (tickets 03 and 04)
//!
//! - `auth::page_owner(host, req).await -> Option<OwnerSession>`: `None`
//!   means "not signed in"; answer with `auth::login_redirect(req)` (a 303
//!   to `/login?next=<path and query>`).
//! - `OwnerSession::csrf_token() -> String`: put it in
//!   `<meta name="csrf-token" content="…">`. Scripts send it as the
//!   `X-CSRF-Token` header on `/api/v1` writes; HTML forms send it as the
//!   hidden field `csrf_token`. A page that handles its own form `POST`
//!   checks it with `OwnerSession::verify_csrf(&field)`.
//! - Sign-out: a form `POST /logout` with the hidden field `csrf_token`.
//!
//! # Agent auth (ticket 06)
//!
//! - Personal access tokens `bkm_…` ([`pat`]): made, listed and revoked on
//!   `/admin/tokens` ([`admin`]) with a session + CSRF, never with a token.
//! - OAuth 2.1 for MCP clients ([`oauth`]): the Worker is the authorization
//!   server and the resource server; access tokens `bkma_…` (1 h) are bound
//!   to `<origin>/mcp` or `<origin>/api/v1`, refresh tokens `bkmr_…` rotate.
//!
//! # Owner-only API calls
//!
//! [`OwnerAuth::from_request`] accepts (a) `Authorization: Bearer` with a
//! personal access token or an OAuth access token for the request's
//! resource, no CSRF needed; or (b) a live session cookie, and then an
//! unsafe method (`POST`, `PUT`, `PATCH`, `DELETE`) must carry
//! `X-CSRF-Token`. It returns the scope; [`OwnerAuth::require`] refuses a
//! `read` credential on a write tool (403 `insufficient_scope`).
//! [`with_challenge`] adds the `WWW-Authenticate` header to 401 and 403
//! answers. Tokens are never logged.

pub mod admin;
mod config;
pub(crate) mod crypto;
mod email;
mod forms;
mod google;
pub mod introspect;
pub mod oauth;
mod owner;
mod page;
pub mod pat;
mod routes;
pub mod scope;
mod session;
mod store;

use url::form_urlencoded;

use crate::host::Host;
use crate::http::{Request, Response};

pub use config::AuthConfig;
pub use email::{FROM_ADDRESS, ZEPTOMAIL_URL, magic_link_request};
pub use google::{AUTH_URL as GOOGLE_AUTH_URL, TOKEN_URL as GOOGLE_TOKEN_URL};
pub use owner::{Credential, INSUFFICIENT_SCOPE, INVALID_TOKEN, OwnerAuth, with_challenge};
pub use page::{redirect, safe_next};
pub use routes::{LOGIN_CSRF_COOKIE, handle, is_auth_path};
pub use scope::AccessScope;
pub use session::{OwnerSession, SESSION_COOKIE};

/// The signed-in owner of an HTML page request, or `None`. A storage
/// failure counts as "not signed in" (the host logged it).
pub async fn page_owner(host: &dyn Host, req: &Request) -> Option<OwnerSession> {
    OwnerSession::from_request(host, req).await.ok().flatten()
}

/// `303` to `/login?next=<this path and query>`.
#[must_use]
pub fn login_redirect(req: &Request) -> Response {
    let mut here = req.url.path().to_owned();
    if let Some(q) = req.url.query() {
        here.push('?');
        here.push_str(q);
    }
    let next: String = form_urlencoded::byte_serialize(here.as_bytes()).collect();
    redirect(&format!("/login?next={next}"))
}

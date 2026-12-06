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
//! # Write tools on `/api/v1`
//!
//! [`OwnerAuth::from_request`] accepts (a) `Authorization: Bearer
//! <DEV_OWNER_TOKEN>` (until ticket 06 brings personal access tokens), no
//! CSRF needed; or (b) a live session cookie, and then an unsafe method
//! (`POST`, `PUT`, `PATCH`, `DELETE`) must carry `X-CSRF-Token`.

mod config;
mod crypto;
mod email;
mod forms;
mod google;
mod page;
mod routes;
mod session;
mod store;

use bookmarks_tools::{ErrorKind, ToolError};
use subtle::ConstantTimeEq;
use url::form_urlencoded;

use crate::host::Host;
use crate::http::{Request, Response};

pub use config::AuthConfig;
pub use email::{FROM_ADDRESS, ZEPTOMAIL_URL, magic_link_request};
pub use google::{AUTH_URL as GOOGLE_AUTH_URL, TOKEN_URL as GOOGLE_TOKEN_URL};
pub use page::{redirect, safe_next};
pub use routes::{LOGIN_CSRF_COOKIE, handle, is_auth_path};
pub use session::{OwnerSession, SESSION_COOKIE};

/// Name of the development owner token secret.
pub const DEV_OWNER_TOKEN: &str = "DEV_OWNER_TOKEN";

/// Shortest accepted token: a guessable dev token is refused.
const MIN_TOKEN_LEN: usize = 16;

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

/// Proof that the request comes from the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerAuth {
    _private: (),
}

impl OwnerAuth {
    /// Check the request's credential: a bearer token, or a session cookie
    /// (with `X-CSRF-Token` on unsafe methods).
    ///
    /// # Errors
    /// 401 `unauthorized` when there is no valid credential; 403
    /// `csrf_invalid` for a cookie write without the session's CSRF token;
    /// 500 when the session store fails.
    pub async fn from_request(host: &dyn Host, req: &Request) -> Result<Self, ToolError> {
        if let Some(header) = req.header("authorization") {
            return Self::bearer(host, header);
        }
        let Some(session) = OwnerSession::from_request(host, req).await? else {
            return Err(ToolError::unauthorized(
                "This tool needs owner auth: sign in at /login, or send Authorization: Bearer <token>",
            ));
        };
        let safe = matches!(req.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        if !safe && !session.verify_csrf(req.header("x-csrf-token").unwrap_or_default()) {
            return Err(ToolError::new(
                ErrorKind::Forbidden,
                "csrf_invalid",
                "A signed-in write needs the X-CSRF-Token header from the page's csrf-token meta tag",
            ));
        }
        Ok(Self { _private: () })
    }

    fn bearer(host: &dyn Host, header: &str) -> Result<Self, ToolError> {
        let Some(given) = header
            .strip_prefix("Bearer ")
            .or_else(|| header.strip_prefix("bearer "))
            .map(str::trim)
        else {
            return Err(ToolError::unauthorized(
                "This tool needs owner auth: send Authorization: Bearer <token>",
            ));
        };
        let Some(expected) = host
            .var(DEV_OWNER_TOKEN)
            .filter(|t| t.len() >= MIN_TOKEN_LEN)
        else {
            return Err(ToolError::unauthorized(
                "Bearer tokens are refused: no owner credential is configured on this install",
            ));
        };
        if bool::from(given.as_bytes().ct_eq(expected.as_bytes())) {
            Ok(Self { _private: () })
        } else {
            Err(ToolError::unauthorized("The owner token is not valid"))
        }
    }
}

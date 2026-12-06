//! Owner sessions: the cookie, the D1 row and the CSRF token derived from it.

use crate::auth::crypto::{hash_hex, random_token, secrets_equal};
use crate::auth::store::{self, Method};
use crate::host::{Host, HostError};
use crate::http::Request;

/// Name of the session cookie.
pub const SESSION_COOKIE: &str = "bookmarks_session";
/// Session lifetime: 14 days.
pub const SESSION_TTL_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// Prefix that separates the CSRF derivation from the stored session hash.
const CSRF_DOMAIN: &str = "bookmarks-csrf\u{0}";

/// A signed-in owner, found from the session cookie of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerSession {
    /// The raw session id (the cookie value). Never stored, never logged.
    id: String,
}

impl OwnerSession {
    /// The CSRF token of this session. Pages put it in
    /// `<meta name="csrf-token" content="…">` (for `fetch` with the
    /// `X-CSRF-Token` header) and in the hidden form field `csrf_token`.
    ///
    /// It is SHA-256 of the session id with a fixed prefix: stable for the
    /// whole session, unknown to anyone without the cookie, and different
    /// from the hash stored in D1.
    #[must_use]
    pub fn csrf_token(&self) -> String {
        hash_hex(&format!("{CSRF_DOMAIN}{}", self.id))
    }

    /// True when `token` is this session's CSRF token (constant time).
    #[must_use]
    pub fn verify_csrf(&self, token: &str) -> bool {
        secrets_equal(token.trim(), &self.csrf_token())
    }

    /// The hash of the session id, as stored in D1.
    #[must_use]
    pub(crate) fn hash(&self) -> String {
        hash_hex(&self.id)
    }

    /// Look up the session of `req`. `None` without a cookie, or when the
    /// session is unknown, revoked or expired.
    ///
    /// # Errors
    /// A storage failure.
    pub async fn from_request(host: &dyn Host, req: &Request) -> Result<Option<Self>, HostError> {
        let Some(id) = cookie(req, SESSION_COOKIE) else {
            return Ok(None);
        };
        if !crate::auth::crypto::is_token_shaped(id) {
            return Ok(None);
        }
        let session = Self { id: id.to_owned() };
        Ok(store::session_is_live(host, &session.hash())
            .await?
            .then_some(session))
    }

    /// Start a new session.
    ///
    /// # Errors
    /// A storage failure, or no randomness.
    pub async fn create(host: &dyn Host, method: Method) -> Result<Self, HostError> {
        let id = random_token().ok_or(HostError::Storage)?;
        let session = Self { id };
        store::insert_session(host, &session.hash(), method, SESSION_TTL_MS).await?;
        Ok(session)
    }

    /// The `Set-Cookie` value that stores this session in the browser.
    #[must_use]
    pub fn set_cookie(&self) -> String {
        let max_age = SESSION_TTL_MS / 1000;
        format!(
            "{SESSION_COOKIE}={}; Max-Age={max_age}; Path=/; HttpOnly; Secure; SameSite=Lax",
            self.id
        )
    }
}

/// The `Set-Cookie` value that deletes the session cookie.
#[must_use]
pub fn clear_session_cookie() -> String {
    format!("{SESSION_COOKIE}=; Max-Age=0; Path=/; HttpOnly; Secure; SameSite=Lax")
}

/// The value of cookie `name` in the request's `Cookie` header.
#[must_use]
pub fn cookie<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("cookie"))
        .flat_map(|(_, v)| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())
}

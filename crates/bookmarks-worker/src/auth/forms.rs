//! The pre-session forms of `/login`: the page with its CSRF cookie,
//! form fields, the double-submit check and the rate limit.

use url::form_urlencoded;

use crate::auth::config::AuthConfig;
use crate::auth::crypto::{is_token_shaped, random_token, secrets_equal};
use crate::auth::page::{LoginPage, safe_next};
use crate::auth::session::cookie;
use crate::host::Host;
use crate::http::{Request, Response};

/// Cookie of the pre-session CSRF token (double submit).
pub const LOGIN_CSRF_COOKIE: &str = "bookmarks_login_csrf";

/// The login page for this request: its CSRF token (reused from the
/// cookie, or new) and the methods on offer.
pub(super) fn page(req: &Request, cfg: &AuthConfig, next: &str) -> (LoginPage, String) {
    let csrf = cookie(req, LOGIN_CSRF_COOKIE)
        .filter(|c| is_token_shaped(c))
        .map(str::to_owned)
        .or_else(random_token)
        .unwrap_or_default();
    let set = format!(
        "{LOGIN_CSRF_COOKIE}={csrf}; Max-Age=3600; Path=/login; HttpOnly; Secure; SameSite=Strict"
    );
    let mut page = LoginPage::new(csrf, next);
    page.google = cfg.google.is_some();
    page.password = cfg.password.is_some();
    (page, set)
}

pub(super) fn show(req: &Request, cfg: &AuthConfig, status: u16, error: &str) -> Response {
    let next = safe_next(form_field(req, "next").as_deref());
    let (mut p, set) = page(req, cfg, &next);
    p.error = Some(error.to_owned());
    p.respond(status).header("set-cookie", set)
}

/// The decoded form fields of a `POST` body.
pub(super) fn form_field(req: &Request, name: &str) -> Option<String> {
    form_urlencoded::parse(&req.body)
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// The double-submit check of a pre-session form.
fn login_csrf_ok(req: &Request) -> bool {
    match (
        cookie(req, LOGIN_CSRF_COOKIE),
        form_field(req, "csrf_token"),
    ) {
        (Some(c), Some(f)) => is_token_shaped(c) && secrets_equal(&f, c),
        _ => false,
    }
}

/// Rate limit and CSRF for a sign-in form; `Some` is the refusal page.
pub(super) async fn guard(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Option<Response> {
    // A rate-limiter failure lets the call through (the host logged it).
    if !host.rate_limit_auth(req.client_ip()).await.unwrap_or(true) {
        return Some(
            show(
                req,
                cfg,
                429,
                "Too many attempts. Wait a minute and try again.",
            )
            .header("retry-after", "60"),
        );
    }
    if !login_csrf_ok(req) {
        return Some(show(req, cfg, 403, "The form expired. Try again."));
    }
    None
}

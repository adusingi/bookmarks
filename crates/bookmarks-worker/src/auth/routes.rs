//! The sign-in routes: `/login`, `/login/email`, `/login/password`,
//! `/login/google`, `/login/google/callback` and `/logout`.
//!
//! Forms before sign-in carry a double-submit CSRF token (cookie
//! [`LOGIN_CSRF_COOKIE`] = hidden field `csrf_token`); `/logout` carries the
//! session's CSRF token. Every route that sends email, checks a password or
//! uses a token counts against the sign-in rate limit.

use url::form_urlencoded;

use crate::auth::config::AuthConfig;
use crate::auth::crypto::{hash_hex, is_token_shaped, random_token, secrets_equal};
use crate::auth::forms::{form_field, guard, page, show};
use crate::auth::page::{html, redirect, safe_next};
use crate::auth::session::{OwnerSession, clear_session_cookie, cookie};
use crate::auth::store::{self, Method, TokenKind};
use crate::auth::{email, google};
use crate::host::Host;
use crate::http::{Request, Response};

pub use crate::auth::forms::LOGIN_CSRF_COOKIE;
/// Magic-link lifetime: 15 minutes.
pub const EMAIL_TOKEN_TTL_MS: i64 = 15 * 60 * 1000;

/// True for the paths this module answers.
#[must_use]
pub fn is_auth_path(path: &str) -> bool {
    path == "/logout" || path == "/login" || path.starts_with("/login/")
}

/// Answer a sign-in route (the caller checked [`is_auth_path`]).
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let cfg = AuthConfig::from_host(host);
    match (req.method.as_str(), req.url.path()) {
        ("GET" | "HEAD", "/login") => login_page(host, req, &cfg).await,
        ("POST", "/login") => request_link(host, req, &cfg).await,
        ("GET" | "HEAD", "/login/email") => confirm_page(req, &cfg),
        ("POST", "/login/email") => use_link(host, req, &cfg).await,
        ("POST", "/login/password") if cfg.password.is_some() => password(host, req, &cfg).await,
        ("GET" | "HEAD", "/login/google") if cfg.google.is_some() => {
            google_start(host, req, &cfg).await
        }
        ("GET" | "HEAD", google::CALLBACK_PATH) => google_callback(host, req, &cfg).await,
        ("POST", "/logout") => logout(host, req).await,
        (_, "/login" | "/login/email" | "/login/password" | "/logout") => {
            html(405, "Method not allowed".to_owned()).header("allow", "GET, POST")
        }
        _ => html(404, "Not found".to_owned()),
    }
}

async fn login_page(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    let next = safe_next(req.query("next").as_deref());
    if let Ok(Some(_)) = OwnerSession::from_request(host, req).await {
        return redirect(&next);
    }
    let (mut p, set) = page(req, cfg, &next);
    if req.query("sent").is_some() {
        p.notice = Some(
            "If that address is the owner's, a sign-in link is on its way. \
             It works once, for 15 minutes."
                .to_owned(),
        );
    } else if req.query("signed_out").is_some() {
        p.notice = Some("You are signed out.".to_owned());
    }
    p.respond(200).header("set-cookie", set)
}

async fn request_link(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    if let Some(refusal) = guard(host, req, cfg).await {
        return refusal;
    }
    let next = safe_next(form_field(req, "next").as_deref());
    let address = form_field(req, "email").unwrap_or_default();
    // Every address gets the same reply; only the owner's gets a link.
    if cfg.is_owner_email(&address)
        && let Err(e) = send_link(host, req, cfg, &next).await
    {
        host.log(&format!("magic link not created: {e:?}"));
    }
    let query: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("sent", "1")
        .append_pair("next", &next)
        .finish();
    redirect(&format!("/login?{query}"))
}

async fn send_link(
    host: &dyn Host,
    req: &Request,
    cfg: &AuthConfig,
    next: &str,
) -> Result<(), crate::host::HostError> {
    let (Some(token), Some(to)) = (random_token(), cfg.owner_email.as_deref()) else {
        return Err(crate::host::HostError::Storage);
    };
    let data = serde_json::json!({ "next": next }).to_string();
    store::insert_token(
        host,
        TokenKind::Email,
        &hash_hex(&token),
        &data,
        EMAIL_TOKEN_TTL_MS,
    )
    .await?;
    let origin = req.url.origin().ascii_serialization();
    let link = format!("{origin}/login/email?token={token}");
    email::send_magic_link(host, cfg.zepto_token.as_deref(), to, &link);
    Ok(())
}

/// The link from the email opens a confirm page: a `GET` never signs in,
/// so a mail scanner that opens links cannot use the token up.
fn confirm_page(req: &Request, cfg: &AuthConfig) -> Response {
    let (mut p, set) = page(req, cfg, &safe_next(None));
    match req.query("token").filter(|t| is_token_shaped(t)) {
        Some(token) => p.confirm_token = Some(token),
        None => p.error = Some(LINK_INVALID.to_owned()),
    }
    let status = if p.error.is_some() { 400 } else { 200 };
    p.respond(status).header("set-cookie", set)
}

const LINK_INVALID: &str =
    "This sign-in link is not valid, was used already, or has expired. Ask for a new one.";

async fn use_link(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    if let Some(refusal) = guard(host, req, cfg).await {
        return refusal;
    }
    let token = form_field(req, "token").unwrap_or_default();
    if !is_token_shaped(&token) {
        return show(req, cfg, 400, LINK_INVALID);
    }
    match store::consume_token(host, TokenKind::Email, &hash_hex(&token)).await {
        Ok(Some(data)) => {
            let next = serde_json::from_str::<serde_json::Value>(&data)
                .ok()
                .and_then(|v| v.get("next").and_then(|n| n.as_str()).map(str::to_owned));
            sign_in(host, req, cfg, Method::Email, &safe_next(next.as_deref())).await
        }
        Ok(None) => show(req, cfg, 400, LINK_INVALID),
        Err(_) => show(req, cfg, 500, "Internal error; retry later."),
    }
}

async fn password(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    if let Some(refusal) = guard(host, req, cfg).await {
        return refusal;
    }
    let given = form_field(req, "password").unwrap_or_default();
    match cfg.password.as_deref() {
        Some(expected) if secrets_equal(&given, expected) => {
            let next = safe_next(form_field(req, "next").as_deref());
            sign_in(host, req, cfg, Method::Password, &next).await
        }
        _ => show(req, cfg, 401, "Wrong password."),
    }
}

async fn google_start(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    if !host.rate_limit_auth(req.client_ip()).await.unwrap_or(true) {
        return show(
            req,
            cfg,
            429,
            "Too many attempts. Wait a minute and try again.",
        );
    }
    let Some((client_id, _)) = cfg.google.as_ref() else {
        return html(404, "Not found".to_owned());
    };
    let origin = req.url.origin().ascii_serialization();
    let next = safe_next(req.query("next").as_deref());
    match google::start(host, client_id, &origin, &next).await {
        Ok((url, state)) => redirect(&url).header(
            "set-cookie",
            format!(
                "{}={state}; Max-Age=600; Path=/login/google; HttpOnly; Secure; SameSite=Lax",
                google::STATE_COOKIE
            ),
        ),
        Err(_) => show(req, cfg, 500, "Internal error; retry later."),
    }
}

async fn google_callback(host: &dyn Host, req: &Request, cfg: &AuthConfig) -> Response {
    if !host.rate_limit_auth(req.client_ip()).await.unwrap_or(true) {
        return show(
            req,
            cfg,
            429,
            "Too many attempts. Wait a minute and try again.",
        );
    }
    let origin = req.url.origin().ascii_serialization();
    let state = req.query("state");
    let code = req.query("code").filter(|_| req.query("error").is_none());
    let cookie_state = cookie(req, google::STATE_COOKIE);
    let clear = format!(
        "{}=; Max-Age=0; Path=/login/google; HttpOnly; Secure; SameSite=Lax",
        google::STATE_COOKIE
    );
    let result = google::finish(
        host,
        cfg,
        &origin,
        state.as_deref(),
        code.as_deref(),
        cookie_state,
    )
    .await;
    match result {
        Ok(next) => sign_in(host, req, cfg, Method::Google, &next)
            .await
            .header("set-cookie", clear),
        Err(reason) => {
            host.log(&format!("google sign-in refused: {reason:?}"));
            show(
                req,
                cfg,
                403,
                "Google sign-in failed. Only the owner's verified Google address can sign in.",
            )
            .header("set-cookie", clear)
        }
    }
}

/// Start a session, end the browser's previous one, and go to `next`.
async fn sign_in(
    host: &dyn Host,
    req: &Request,
    cfg: &AuthConfig,
    method: Method,
    next: &str,
) -> Response {
    if let Ok(Some(old)) = OwnerSession::from_request(host, req).await {
        // Best effort: the old session expires anyway.
        let _ = store::revoke_session(host, &old.hash()).await;
    }
    match OwnerSession::create(host, method).await {
        Ok(session) => redirect(next).header("set-cookie", session.set_cookie()),
        Err(_) => show(req, cfg, 500, "Internal error; retry later."),
    }
}

async fn logout(host: &dyn Host, req: &Request) -> Response {
    match OwnerSession::from_request(host, req).await {
        Ok(Some(session)) => {
            let token = form_field(req, "csrf_token")
                .or_else(|| req.header("x-csrf-token").map(str::to_owned))
                .unwrap_or_default();
            if !session.verify_csrf(&token) {
                return html(
                    403,
                    "The form expired. Reload the page and try again.".to_owned(),
                );
            }
            if store::revoke_session(host, &session.hash()).await.is_err() {
                return html(500, "Internal error; retry later.".to_owned());
            }
        }
        Ok(None) => {}
        Err(_) => return html(500, "Internal error; retry later.".to_owned()),
    }
    redirect("/login?signed_out=1").header("set-cookie", clear_session_cookie())
}

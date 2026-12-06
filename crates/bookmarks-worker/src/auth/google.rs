//! "Continue with Google": OpenID Connect authorization code flow with
//! PKCE (S256), `state` and `nonce`. Only a verified `OWNER_EMAIL` gets in.
//!
//! The ID token comes straight from Google's token endpoint over TLS, in
//! exchange for our client secret and PKCE verifier, so its signature is
//! not checked again (OpenID Connect Core 3.1.3.7, Google's OIDC guide);
//! `iss`, `aud`, `exp`, `nonce`, `email_verified` and `email` are.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::form_urlencoded;

use crate::auth::config::AuthConfig;
use crate::auth::crypto::{b64url_decode, hash_hex, random_token, sha256_b64url};
use crate::auth::store::{self, TokenKind};
use crate::host::{Host, HostError, Outbound};

/// Google's authorization endpoint.
pub const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
/// Google's token endpoint.
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// Path of our redirect URI.
pub const CALLBACK_PATH: &str = "/login/google/callback";
/// Cookie that binds the `state` to the browser that started the flow.
pub const STATE_COOKIE: &str = "bookmarks_google_state";
/// Lifetime of a started sign-in: 10 minutes.
const STATE_TTL_MS: i64 = 10 * 60 * 1000;

/// What the state row keeps until the callback.
#[derive(Serialize, Deserialize)]
struct Pending {
    verifier: String,
    nonce: String,
    next: String,
}

/// Why a Google sign-in was refused. The page shows one neutral message;
/// the reason goes to the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Missing, unknown, used or expired state, or not this browser's.
    State,
    /// Google answered with an error, or the token exchange failed.
    Exchange,
    /// The ID token is malformed or its claims do not match.
    Token,
    /// The email is not verified.
    Unverified,
    /// The email is not `OWNER_EMAIL`.
    NotOwner,
}

/// Start a sign-in: store the state and return (the Google URL, the
/// state for the cookie).
///
/// # Errors
/// A storage failure, or no randomness.
pub async fn start(
    host: &dyn Host,
    client_id: &str,
    origin: &str,
    next: &str,
) -> Result<(String, String), HostError> {
    let (Some(state), Some(verifier), Some(nonce)) =
        (random_token(), random_token(), random_token())
    else {
        return Err(HostError::Storage);
    };
    let pending = Pending {
        verifier: verifier.clone(),
        nonce: nonce.clone(),
        next: next.to_owned(),
    };
    let data = serde_json::to_string(&pending).map_err(|_| HostError::Storage)?;
    store::insert_token(
        host,
        TokenKind::Google,
        &hash_hex(&state),
        &data,
        STATE_TTL_MS,
    )
    .await?;
    let query: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", &format!("{origin}{CALLBACK_PATH}"))
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email")
        .append_pair("state", &state)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge", &sha256_b64url(&verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account")
        .finish();
    Ok((format!("{AUTH_URL}?{query}"), state))
}

/// Finish a sign-in from the callback's `state` and `code` and the state
/// cookie. Returns the `next` path.
///
/// # Errors
/// The [`Refusal`]; a storage failure is a `State` refusal (logged).
pub async fn finish(
    host: &dyn Host,
    cfg: &AuthConfig,
    origin: &str,
    state: Option<&str>,
    code: Option<&str>,
    cookie_state: Option<&str>,
) -> Result<String, Refusal> {
    let (Some((client_id, secret)), Some(state)) = (cfg.google.as_ref(), state) else {
        return Err(Refusal::State);
    };
    // The state must be the one this browser started (login CSRF).
    if cookie_state != Some(state) {
        return Err(Refusal::State);
    }
    let data = store::consume_token(host, TokenKind::Google, &hash_hex(state))
        .await
        .map_err(|_| Refusal::State)?
        .ok_or(Refusal::State)?;
    let pending: Pending = serde_json::from_str(&data).map_err(|_| Refusal::State)?;
    let code = code.filter(|c| !c.is_empty()).ok_or(Refusal::Exchange)?;
    let body: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("code", code)
        .append_pair("client_id", client_id)
        .append_pair("client_secret", secret)
        .append_pair("redirect_uri", &format!("{origin}{CALLBACK_PATH}"))
        .append_pair("grant_type", "authorization_code")
        .append_pair("code_verifier", &pending.verifier)
        .finish();
    let req = Outbound::post(TOKEN_URL, body, 10_000, 64 * 1024)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json");
    let res = host.fetch(&req).await.map_err(|_| Refusal::Exchange)?;
    if !res.ok() {
        host.log(&format!("google token exchange: status {}", res.status));
        return Err(Refusal::Exchange);
    }
    let reply: Value = serde_json::from_slice(&res.body).map_err(|_| Refusal::Exchange)?;
    let id_token = reply
        .get("id_token")
        .and_then(Value::as_str)
        .ok_or(Refusal::Exchange)?;
    let claims = decode_claims(id_token).ok_or(Refusal::Token)?;
    check_claims(&claims, client_id, &pending.nonce, host.now_ms(), cfg)?;
    Ok(pending.next)
}

/// The payload of a JWT, unverified.
fn decode_claims(jwt: &str) -> Option<Value> {
    let mut parts = jwt.split('.');
    let (_header, payload, _sig) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    serde_json::from_slice(&b64url_decode(payload)?).ok()
}

fn check_claims(
    claims: &Value,
    client_id: &str,
    nonce: &str,
    now_ms: i64,
    cfg: &AuthConfig,
) -> Result<(), Refusal> {
    let text = |name: &str| claims.get(name).and_then(Value::as_str);
    let iss_ok = matches!(
        text("iss"),
        Some("https://accounts.google.com" | "accounts.google.com")
    );
    let aud_ok = match claims.get("aud") {
        Some(Value::String(aud)) => aud == client_id,
        Some(Value::Array(auds)) => auds.iter().any(|a| a.as_str() == Some(client_id)),
        _ => false,
    };
    let exp_ok = claims
        .get("exp")
        .and_then(Value::as_i64)
        .is_some_and(|exp| exp.saturating_mul(1000) > now_ms);
    if !(iss_ok && aud_ok && exp_ok && text("nonce") == Some(nonce)) {
        return Err(Refusal::Token);
    }
    // Google documents a boolean, and has sent the string "true".
    let verified = matches!(claims.get("email_verified"), Some(Value::Bool(true)))
        || text("email_verified") == Some("true");
    if !verified {
        return Err(Refusal::Unverified);
    }
    if !text("email").is_some_and(|e| cfg.is_owner_email(e)) {
        return Err(Refusal::NotOwner);
    }
    Ok(())
}

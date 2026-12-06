//! `POST /oauth/token` (authorization code with PKCE S256, refresh token
//! with rotation and reuse detection) and `POST /oauth/revoke` (RFC 7009).

use serde_json::json;

use super::client::{self, Client};
use super::metadata::audience;
use super::store::{self, ACCESS_TTL_MS, Consent, Use};
use super::{json_response, oauth_error};
use crate::auth::crypto::{b64url_decode, hash_hex, secrets_equal, sha256_b64url};
use crate::auth::forms::form_field;
use crate::auth::scope::AccessScope;
use crate::host::Host;
use crate::http::{Request, Response};

fn field(req: &Request, name: &str) -> Option<String> {
    form_field(req, name).filter(|v| !v.is_empty())
}

/// `client_id` and secret from HTTP Basic (RFC 6749 §2.3.1) or the form.
fn credentials(req: &Request) -> (Option<String>, Option<String>, bool) {
    let basic = req
        .header("authorization")
        .and_then(|h| {
            h.strip_prefix("Basic ")
                .or_else(|| h.strip_prefix("basic "))
        })
        .and_then(|b| b64url_decode(&b.trim().replace('+', "-").replace('/', "_")))
        .and_then(|bytes| String::from_utf8(bytes).ok());
    if let Some((id, secret)) = basic.as_deref().and_then(|s| s.split_once(':')) {
        let decode = |v: &str| {
            url::form_urlencoded::parse(format!("v={v}").as_bytes())
                .next()
                .map(|(_, v)| v.into_owned())
        };
        return (decode(id), decode(secret), true);
    }
    (field(req, "client_id"), field(req, "client_secret"), false)
}

/// The authenticated client: a public client names itself; a confidential
/// DCR client must also send its secret.
async fn authenticate(host: &dyn Host, req: &Request) -> Result<Client, Response> {
    let (id, secret, basic) = credentials(req);
    let refused = || {
        let res = oauth_error(401, "invalid_client", "Client authentication failed");
        if basic {
            res.header("www-authenticate", "Basic realm=\"bookmarks\"")
        } else {
            res
        }
    };
    let Some(id) = id else {
        return Err(refused());
    };
    let Ok(client) = client::find(host, &id).await else {
        return Err(refused());
    };
    if let Some(expected) = &client.secret_hash {
        let given = secret.map(|s| hash_hex(&s)).unwrap_or_default();
        if !secrets_equal(&given, expected) {
            return Err(refused());
        }
    }
    Ok(client)
}

fn invalid_grant(desc: &str) -> Response {
    oauth_error(400, "invalid_grant", desc)
}

/// RFC 7636 §4.1: 43–128 characters of `[A-Za-z0-9-._~]`.
fn verifier_ok(v: &str) -> bool {
    (43..=128).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// Answer `POST /oauth/token`.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    if !host.rate_limit(req.client_ip()).await.unwrap_or(true) {
        return oauth_error(429, "slow_down", "Too many requests; retry in a minute")
            .header("retry-after", "60");
    }
    let client = match authenticate(host, req).await {
        Ok(c) => c,
        Err(res) => return res,
    };
    let result = match field(req, "grant_type").as_deref() {
        Some("authorization_code") => code_grant(host, req, &client).await,
        Some("refresh_token") => refresh_grant(host, req, &client).await,
        _ => Err(oauth_error(
            400,
            "unsupported_grant_type",
            "grant_type must be authorization_code or refresh_token",
        )),
    };
    result.unwrap_or_else(|res| res)
}

async fn code_grant(host: &dyn Host, req: &Request, client: &Client) -> Result<Response, Response> {
    let raw = field(req, "code").unwrap_or_default();
    let code = match store::consume_code(host, &raw)
        .await
        .map_err(|_| server_error())?
    {
        Use::Fresh(code) => code,
        Use::Reused(grant) => {
            // OAuth 2.1 §4.1.3: a second use revokes what the first one got.
            if grant.is_some() {
                store::revoke_grant(host, grant)
                    .await
                    .map_err(|_| server_error())?;
            }
            return Err(invalid_grant("The code was used already"));
        }
        Use::Unknown => return Err(invalid_grant("The code is not valid or has expired")),
    };
    if code.consent.client_id != client.client_id {
        return Err(invalid_grant("The code was issued to another client"));
    }
    if field(req, "redirect_uri").is_some_and(|u| u != code.redirect_uri) {
        return Err(invalid_grant(
            "redirect_uri differs from the authorization request",
        ));
    }
    let verifier = field(req, "code_verifier").unwrap_or_default();
    if !verifier_ok(&verifier) || !secrets_equal(&sha256_b64url(&verifier), &code.code_challenge) {
        return Err(invalid_grant("The PKCE code_verifier does not match"));
    }
    check_resource(req, &code.consent)?;
    let grant = store::create_grant(host, &raw, &code.consent)
        .await
        .map_err(|_| server_error())?;
    tokens(host, grant, code.consent.scope).await
}

async fn refresh_grant(
    host: &dyn Host,
    req: &Request,
    client: &Client,
) -> Result<Response, Response> {
    let raw = field(req, "refresh_token").unwrap_or_default();
    // A token of another client is refused without using it up.
    match store::token_grant(host, &raw)
        .await
        .map_err(|_| server_error())?
    {
        Some((_, owner)) if owner != client.client_id => {
            return Err(invalid_grant(
                "The refresh token was issued to another client",
            ));
        }
        _ => {}
    }
    let (grant, consent) = match store::consume_refresh(host, &raw)
        .await
        .map_err(|_| server_error())?
    {
        Use::Fresh(g) => g,
        Use::Reused(grant) => {
            // Reuse of a rotated token: someone else holds the family. End it.
            if grant.is_some() {
                store::revoke_grant(host, grant)
                    .await
                    .map_err(|_| server_error())?;
            }
            return Err(invalid_grant(
                "The refresh token was used already; access is revoked",
            ));
        }
        Use::Unknown => return Err(invalid_grant("The refresh token is not valid")),
    };
    let asked = field(req, "scope");
    if asked.is_some()
        && AccessScope::from_oauth(asked.as_deref()).is_none_or(|s| s > consent.scope)
    {
        return Err(oauth_error(
            400,
            "invalid_scope",
            "The scope is wider than the grant",
        ));
    }
    check_resource(req, &consent)?;
    tokens(host, grant, consent.scope).await
}

fn check_resource(req: &Request, consent: &Consent) -> Result<(), Response> {
    match field(req, "resource") {
        Some(r) if audience(req, Some(&r)).as_deref() != Some(consent.resource.as_str()) => {
            Err(oauth_error(
                400,
                "invalid_target",
                "resource differs from the authorized resource",
            ))
        }
        _ => Ok(()),
    }
}

async fn tokens(host: &dyn Host, grant: i64, scope: AccessScope) -> Result<Response, Response> {
    let (access, refresh) = store::issue(host, grant)
        .await
        .map_err(|_| server_error())?;
    Ok(json_response(
        200,
        &json!({
            "access_token": access,
            "token_type": "Bearer",
            "expires_in": ACCESS_TTL_MS / 1000,
            "refresh_token": refresh,
            "scope": scope.oauth_scope(),
        }),
    ))
}

fn server_error() -> Response {
    oauth_error(500, "server_error", "Internal error; retry later")
}

/// Answer `POST /oauth/revoke`: revoking an access or refresh token ends
/// its whole grant. Unknown tokens get 200 too (RFC 7009 §2.2).
pub async fn revoke(host: &dyn Host, req: &Request) -> Response {
    let client = match authenticate(host, req).await {
        Ok(c) => c,
        Err(res) => return res,
    };
    let raw = field(req, "token").unwrap_or_default();
    match store::token_grant(host, &raw).await {
        Ok(Some((grant, owner))) if owner == client.client_id => {
            if store::revoke_grant(host, Some(grant)).await.is_err() {
                return server_error();
            }
        }
        Ok(_) => {}
        Err(_) => return server_error(),
    }
    json_response(200, &json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifiers() {
        assert!(verifier_ok(&"a".repeat(43)));
        assert!(!verifier_ok(&"a".repeat(42)));
        assert!(!verifier_ok(&"a".repeat(129)));
        assert!(!verifier_ok(&format!("{}+", "a".repeat(43))));
    }
}

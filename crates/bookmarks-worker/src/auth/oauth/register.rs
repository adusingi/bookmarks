//! `POST /oauth/register`: Dynamic Client Registration (RFC 7591). The MCP
//! spec (2026-07-28) deprecates it in favour of Client ID Metadata
//! Documents, but keeps it for older clients; it is open (no initial access
//! token) because nothing happens without the owner's consent, and it
//! counts against the sign-in rate limit.

use serde::Deserialize;
use serde_json::json;

use super::client::{self, Client, MAX_REDIRECT_URIS, valid_redirect_uri};
use super::{json_response, oauth_error};
use crate::auth::crypto::{hash_hex, random_token};
use crate::host::Host;
use crate::http::{Request, Response};

/// Prefix of registered client ids.
pub const CLIENT_PREFIX: &str = "bkmc_";
/// Prefix of client secrets.
pub const SECRET_PREFIX: &str = "bkms_";

#[derive(Deserialize)]
struct Metadata {
    redirect_uris: Option<Vec<String>>,
    client_name: Option<String>,
    token_endpoint_auth_method: Option<String>,
    grant_types: Option<Vec<String>>,
    response_types: Option<Vec<String>>,
}

/// Register a client.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    if !host.rate_limit_auth(req.client_ip()).await.unwrap_or(true) {
        return oauth_error(
            429,
            "slow_down",
            "Too many registrations; retry in a minute",
        )
        .header("retry-after", "60");
    }
    let Ok(meta) = serde_json::from_slice::<Metadata>(&req.body) else {
        return oauth_error(
            400,
            "invalid_client_metadata",
            "The body must be a JSON object",
        );
    };
    let uris = meta.redirect_uris.unwrap_or_default();
    if uris.is_empty()
        || uris.len() > MAX_REDIRECT_URIS
        || !uris.iter().all(|u| valid_redirect_uri(u))
    {
        return oauth_error(
            400,
            "invalid_redirect_uri",
            "redirect_uris: 1 to 10 URIs, each https, http on a loopback address, or a private-use scheme",
        );
    }
    // RFC 7591 §2: the default is client_secret_basic.
    let method = meta
        .token_endpoint_auth_method
        .unwrap_or_else(|| "client_secret_basic".to_owned());
    if !matches!(
        method.as_str(),
        "none" | "client_secret_basic" | "client_secret_post"
    ) {
        return oauth_error(
            400,
            "invalid_client_metadata",
            "token_endpoint_auth_method must be none, client_secret_basic or client_secret_post",
        );
    }
    let grants = meta
        .grant_types
        .unwrap_or_else(|| vec!["authorization_code".to_owned()]);
    let responses = meta
        .response_types
        .unwrap_or_else(|| vec!["code".to_owned()]);
    if !grants
        .iter()
        .all(|g| g == "authorization_code" || g == "refresh_token")
        || !responses.iter().all(|r| r == "code")
    {
        return oauth_error(
            400,
            "invalid_client_metadata",
            "Only the authorization_code and refresh_token grants and the code response type exist",
        );
    }
    let (Some(id), Some(secret)) = (random_token(), random_token()) else {
        return oauth_error(500, "server_error", "Internal error; retry later");
    };
    let client_id = format!("{CLIENT_PREFIX}{id}");
    let secret = (method != "none").then(|| format!("{SECRET_PREFIX}{secret}"));
    let client = Client {
        client_id: client_id.clone(),
        client_name: client::clean_name(meta.client_name.as_deref()),
        redirect_uris: uris,
        secret_hash: secret.as_deref().map(hash_hex),
    };
    if client::save(host, &client, "dcr").await.is_err() {
        return oauth_error(500, "server_error", "Internal error; retry later");
    }
    let mut body = json!({
        "client_id": client_id,
        "client_id_issued_at": host.now_ms() / 1000,
        "client_name": client.client_name,
        "redirect_uris": client.redirect_uris,
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": method,
    });
    if let (Some(secret), Some(obj)) = (secret, body.as_object_mut()) {
        obj.insert("client_secret".into(), secret.into());
        obj.insert("client_secret_expires_at".into(), 0.into());
    }
    json_response(201, &body)
}

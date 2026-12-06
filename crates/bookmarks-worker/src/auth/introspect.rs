//! `GET /api/v1/token`: what the caller's credential is and may do (the
//! CLI's `bookmarks status` and `login`). Not a registry tool: it reads
//! the request's credential, not bookmarks. It never returns the token or
//! its hash.

use bookmarks_core::to_js_iso;
use bookmarks_tools::{ErrorKind, ToolError};
use serde::Serialize;

use crate::auth::crypto::hash_hex;
use crate::auth::pat::{int, text};
use crate::auth::{Credential, OwnerAuth, OwnerSession};
use crate::host::Host;
use crate::http::{Request, Response};
use crate::store::now_text;

/// The route.
pub const TOKEN_PATH: &str = "/api/v1/token";

/// The `data` of a `GET /api/v1/token` answer.
#[derive(Debug, Serialize)]
pub struct TokenInfo {
    /// `personal` (a `bkm_` token), `oauth` (an MCP/OAuth access token) or
    /// `session` (the browser cookie).
    pub kind: &'static str,
    /// `read` or `write`.
    pub scope: &'static str,
    /// The token's name (personal) or the client's name (OAuth).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// When it stops working (ISO 8601, milliseconds); absent: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    /// The audience of an OAuth token (`<origin>/api/v1`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource: Option<String>,
}

fn iso(ms: i64) -> String {
    to_js_iso(&now_text(ms))
}

/// Answer `GET /api/v1/token` (the caller adds rate limit, envelope errors
/// and the `WWW-Authenticate` challenge).
///
/// # Errors
/// 401 without a valid credential, 405 for another method, 500 on storage.
pub async fn handle(host: &dyn Host, req: &Request) -> Result<Response, ToolError> {
    if req.method != "GET" {
        return Err(ToolError::new(
            ErrorKind::MethodNotAllowed,
            "method_not_allowed",
            "Use GET for this route",
        ));
    }
    let auth = OwnerAuth::from_request(host, req).await?;
    let info = describe(host, req, auth).await?;
    let body = serde_json::json!({ "success": true, "data": info });
    Ok(Response::json(200, &body).header("cache-control", "no-store"))
}

async fn describe(host: &dyn Host, req: &Request, auth: OwnerAuth) -> Result<TokenInfo, ToolError> {
    let scope = auth.scope.as_str();
    let info = match auth.credential {
        Credential::PersonalToken(id) => {
            let rows = host
                .query(
                    "SELECT name, expires_at FROM personal_tokens WHERE id = ?1",
                    &[id.into()],
                )
                .await?;
            let row = rows.first();
            TokenInfo {
                kind: "personal",
                scope,
                name: row.and_then(|r| text(r, "name")).map(str::to_owned),
                expires_at: row.and_then(|r| int(r, "expires_at")).map(iso),
                resource: None,
            }
        }
        Credential::OAuth(grant) => {
            let token = req
                .header("authorization")
                .and_then(|h| h.split_once(' '))
                .map(|(_, t)| t.trim())
                .unwrap_or_default();
            let rows = host
                .query(
                    "SELECT g.client_name AS name, g.resource AS resource, t.expires_at AS expires_at \
                     FROM oauth_tokens t JOIN oauth_grants g ON g.id = t.grant_id \
                     WHERE t.token_hash = ?1 AND g.id = ?2",
                    &[hash_hex(token).into(), grant.into()],
                )
                .await?;
            let row = rows.first();
            TokenInfo {
                kind: "oauth",
                scope,
                name: row.and_then(|r| text(r, "name")).map(str::to_owned),
                expires_at: row.and_then(|r| int(r, "expires_at")).map(iso),
                resource: row.and_then(|r| text(r, "resource")).map(str::to_owned),
            }
        }
        Credential::Session => {
            let mut expires_at = None;
            if let Some(session) = OwnerSession::from_request(host, req).await? {
                let rows = host
                    .query(
                        "SELECT expires_at FROM sessions WHERE session_hash = ?1",
                        &[session.hash().into()],
                    )
                    .await?;
                expires_at = rows.first().and_then(|r| int(r, "expires_at")).map(iso);
            }
            TokenInfo {
                kind: "session",
                scope,
                name: None,
                expires_at,
                resource: None,
            }
        }
    };
    Ok(info)
}

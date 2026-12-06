//! Grants (token families): access-token lookup, revocation and the admin
//! list (`migrations/0004_agent_auth.sql`).

use super::store::{ACCESS_PREFIX, Consent, consent};
use crate::auth::crypto::hash_hex;
use crate::auth::pat::{LAST_USED_EVERY_MS, int, text};
use crate::host::{Host, HostError, SqlValue};

/// A live grant, as the admin list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantInfo {
    /// Row id.
    pub id: i64,
    /// What was consented.
    pub consent: Consent,
    /// Times in milliseconds since 1970.
    pub created_at: i64,
    /// Last use of an access token (to the minute).
    pub last_used_at: Option<i64>,
}

/// The grant id and client of a live access or refresh token (revocation).
///
/// # Errors
/// A storage failure.
pub async fn token_grant(host: &dyn Host, raw: &str) -> Result<Option<(i64, String)>, HostError> {
    let rows = host
        .query(
            "SELECT g.id AS id, g.client_id AS client_id FROM oauth_tokens t \
             JOIN oauth_grants g ON g.id = t.grant_id WHERE t.token_hash = ?1",
            &[hash_hex(raw).into()],
        )
        .await?;
    Ok(rows
        .first()
        .and_then(|r| Some((int(r, "id")?, text(r, "client_id")?.to_owned()))))
}

/// The grant behind a live access token, and note its use.
///
/// # Errors
/// A storage failure.
pub async fn verify_access(
    host: &dyn Host,
    raw: &str,
) -> Result<Option<(i64, Consent)>, HostError> {
    if !raw.starts_with(ACCESS_PREFIX) {
        return Ok(None);
    }
    let now = host.now_ms();
    let rows = host
        .query(
            "SELECT g.id AS id, g.client_id AS client_id, g.client_name AS client_name, \
             g.scope AS scope, g.resource AS resource, g.last_used_at AS last_used_at \
             FROM oauth_tokens t JOIN oauth_grants g ON g.id = t.grant_id \
             WHERE t.token_hash = ?1 AND t.kind = 'access' AND t.expires_at > ?2 \
             AND g.revoked_at IS NULL",
            &[hash_hex(raw).into(), now.into()],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let (Some(id), Some(c)) = (int(row, "id"), consent(row)) else {
        return Ok(None);
    };
    if int(row, "last_used_at").is_none_or(|t| now - t >= LAST_USED_EVERY_MS) {
        host.execute(
            "UPDATE oauth_grants SET last_used_at = ?2 WHERE id = ?1",
            &[id.into(), now.into()],
        )
        .await?;
    }
    Ok(Some((id, c)))
}

/// Revoke a grant and delete its tokens (`None`: every grant).
///
/// # Errors
/// A storage failure.
pub async fn revoke_grant(host: &dyn Host, id: Option<i64>) -> Result<u64, HostError> {
    let now = SqlValue::Integer(host.now_ms());
    let Some(id) = id else {
        host.execute("DELETE FROM oauth_tokens", &[]).await?;
        return host
            .execute(
                "UPDATE oauth_grants SET revoked_at = ?1 WHERE revoked_at IS NULL",
                &[now],
            )
            .await;
    };
    host.execute("DELETE FROM oauth_tokens WHERE grant_id = ?1", &[id.into()])
        .await?;
    host.execute(
        "UPDATE oauth_grants SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
        &[id.into(), now],
    )
    .await
}

/// The live grants, newest first.
///
/// # Errors
/// A storage failure.
pub async fn list_grants(host: &dyn Host) -> Result<Vec<GrantInfo>, HostError> {
    let rows = host
        .query(
            "SELECT id, client_id, client_name, scope, resource, created_at, last_used_at \
             FROM oauth_grants WHERE revoked_at IS NULL ORDER BY id DESC",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(GrantInfo {
                id: int(r, "id")?,
                consent: consent(r)?,
                created_at: int(r, "created_at")?,
                last_used_at: int(r, "last_used_at"),
            })
        })
        .collect())
}

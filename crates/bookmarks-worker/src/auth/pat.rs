//! Personal access tokens (`bkm_…`): made and revoked by the signed-in
//! owner on `/admin/tokens`, used as `Authorization: Bearer` on `/api/v1`
//! (and later UTCP, the CLI and the iOS Shortcut). Only the SHA-256 is
//! stored (`migrations/0004_agent_auth.sql`).

use crate::auth::crypto::{hash_hex, random_token};
use crate::auth::scope::AccessScope;
use crate::host::{Host, HostError, Row};

/// Prefix of every personal access token (for secret scanners).
pub const PAT_PREFIX: &str = "bkm_";
/// Longest token name.
pub const MAX_NAME_CHARS: usize = 80;
/// `last_used_at` is written at most once per this many milliseconds.
pub(crate) const LAST_USED_EVERY_MS: i64 = 60_000;

/// A token as the admin list shows it (never the secret).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatInfo {
    /// Row id (the revoke form sends it).
    pub id: i64,
    /// The owner's name for it.
    pub name: String,
    /// `bkm_` and the first 4 characters of the secret, to tell tokens apart.
    pub hint: String,
    /// What it may do.
    pub scope: AccessScope,
    /// Times in milliseconds since 1970.
    pub created_at: i64,
    /// `None`: no expiry.
    pub expires_at: Option<i64>,
    /// Last use (to the minute).
    pub last_used_at: Option<i64>,
    /// Set once revoked.
    pub revoked_at: Option<i64>,
}

/// True when `value` is shaped like a personal access token.
#[must_use]
pub fn is_pat(value: &str) -> bool {
    value
        .strip_prefix(PAT_PREFIX)
        .is_some_and(crate::auth::crypto::is_token_shaped)
}

/// Make a token. Returns the secret: show it once, it is not stored.
///
/// # Errors
/// A storage failure, or no randomness.
pub async fn create(
    host: &dyn Host,
    name: &str,
    scope: AccessScope,
    expires_at: Option<i64>,
) -> Result<String, HostError> {
    let secret = random_token().ok_or(HostError::Storage)?;
    let token = format!("{PAT_PREFIX}{secret}");
    let hint: String = token.chars().take(PAT_PREFIX.len() + 4).collect();
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    host.execute(
        "INSERT INTO personal_tokens (name, token_hash, hint, scope, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[
            name.into(),
            hash_hex(&token).into(),
            hint.into(),
            scope.as_str().into(),
            host.now_ms().into(),
            expires_at.map_or(crate::host::SqlValue::Null, Into::into),
        ],
    )
    .await?;
    Ok(token)
}

/// The scope and id of a live token (known, not revoked, not expired), and
/// note its use. `None` for anything else.
///
/// # Errors
/// A storage failure.
pub async fn verify(host: &dyn Host, token: &str) -> Result<Option<(i64, AccessScope)>, HostError> {
    if !is_pat(token) {
        return Ok(None);
    }
    let now = host.now_ms();
    let rows = host
        .query(
            "SELECT id, scope, last_used_at FROM personal_tokens \
             WHERE token_hash = ?1 AND revoked_at IS NULL \
             AND (expires_at IS NULL OR expires_at > ?2)",
            &[hash_hex(token).into(), now.into()],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let (Some(id), Some(scope)) = (
        int(row, "id"),
        text(row, "scope").and_then(AccessScope::parse),
    ) else {
        return Ok(None);
    };
    if int(row, "last_used_at").is_none_or(|t| now - t >= LAST_USED_EVERY_MS) {
        host.execute(
            "UPDATE personal_tokens SET last_used_at = ?2 WHERE id = ?1",
            &[id.into(), now.into()],
        )
        .await?;
    }
    Ok(Some((id, scope)))
}

/// Every token, newest first (revoked ones too).
///
/// # Errors
/// A storage failure.
pub async fn list(host: &dyn Host) -> Result<Vec<PatInfo>, HostError> {
    let rows = host
        .query(
            "SELECT id, name, hint, scope, created_at, expires_at, last_used_at, revoked_at \
             FROM personal_tokens ORDER BY id DESC",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(PatInfo {
                id: int(r, "id")?,
                name: text(r, "name")?.to_owned(),
                hint: text(r, "hint")?.to_owned(),
                scope: text(r, "scope").and_then(AccessScope::parse)?,
                created_at: int(r, "created_at")?,
                expires_at: int(r, "expires_at"),
                last_used_at: int(r, "last_used_at"),
                revoked_at: int(r, "revoked_at"),
            })
        })
        .collect())
}

/// Revoke one token (`None` id: every token). Returns how many changed.
///
/// # Errors
/// A storage failure.
pub async fn revoke(host: &dyn Host, id: Option<i64>) -> Result<u64, HostError> {
    let now = host.now_ms();
    match id {
        Some(id) => {
            host.execute(
                "UPDATE personal_tokens SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
                &[id.into(), now.into()],
            )
            .await
        }
        None => {
            host.execute(
                "UPDATE personal_tokens SET revoked_at = ?1 WHERE revoked_at IS NULL",
                &[now.into()],
            )
            .await
        }
    }
}

pub(crate) fn int(row: &Row, key: &str) -> Option<i64> {
    row.get(key).and_then(serde_json::Value::as_i64)
}

pub(crate) fn text<'a>(row: &'a Row, key: &str) -> Option<&'a str> {
    row.get(key).and_then(serde_json::Value::as_str)
}

//! The SQL of sign-in: single-use tokens and sessions (`migrations/0003_auth.sql`).
//! Every function takes hashes, never raw secrets.

use crate::host::{Host, HostError, SqlValue};

/// What a single-use token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// A magic link.
    Email,
    /// The state of a Google sign-in.
    Google,
}

impl TokenKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Google => "google",
        }
    }
}

/// How a session was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Magic link.
    Email,
    /// Google.
    Google,
    /// `ADMIN_PASSWORD`.
    Password,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Google => "google",
            Self::Password => "password",
        }
    }
}

/// Store a new single-use token, and delete expired tokens and sessions.
///
/// # Errors
/// A storage failure.
pub async fn insert_token(
    host: &dyn Host,
    kind: TokenKind,
    token_hash: &str,
    data: &str,
    ttl_ms: i64,
) -> Result<(), HostError> {
    let now = host.now_ms();
    purge_expired(host, now).await?;
    host.execute(
        "INSERT INTO auth_tokens (token_hash, kind, data, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        &[
            token_hash.into(),
            kind.as_str().into(),
            data.into(),
            now.into(),
            now.saturating_add(ttl_ms).into(),
        ],
    )
    .await?;
    Ok(())
}

/// Use a token: mark it used and return its data. One `UPDATE` does both,
/// so two concurrent uses cannot both succeed. `None` when the token is
/// unknown, of another kind, used or expired.
///
/// # Errors
/// A storage failure.
pub async fn consume_token(
    host: &dyn Host,
    kind: TokenKind,
    token_hash: &str,
) -> Result<Option<String>, HostError> {
    let now = host.now_ms();
    let rows = host
        .query(
            "UPDATE auth_tokens SET used_at = ?3 \
             WHERE token_hash = ?1 AND kind = ?2 AND used_at IS NULL AND expires_at > ?3 \
             RETURNING data",
            &[token_hash.into(), kind.as_str().into(), now.into()],
        )
        .await?;
    Ok(rows
        .into_iter()
        .next()
        .and_then(|row| row.get("data").and_then(|d| d.as_str()).map(str::to_owned)))
}

/// Store a new session.
///
/// # Errors
/// A storage failure.
pub async fn insert_session(
    host: &dyn Host,
    session_hash: &str,
    method: Method,
    ttl_ms: i64,
) -> Result<(), HostError> {
    let now = host.now_ms();
    purge_expired(host, now).await?;
    host.execute(
        "INSERT INTO sessions (session_hash, method, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4)",
        &[
            session_hash.into(),
            method.as_str().into(),
            now.into(),
            now.saturating_add(ttl_ms).into(),
        ],
    )
    .await?;
    Ok(())
}

/// True when the session exists, is not revoked and has not expired.
///
/// # Errors
/// A storage failure.
pub async fn session_is_live(host: &dyn Host, session_hash: &str) -> Result<bool, HostError> {
    let rows = host
        .query(
            "SELECT 1 AS live FROM sessions \
             WHERE session_hash = ?1 AND revoked_at IS NULL AND expires_at > ?2",
            &[session_hash.into(), host.now_ms().into()],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Revoke a session (sign-out).
///
/// # Errors
/// A storage failure.
pub async fn revoke_session(host: &dyn Host, session_hash: &str) -> Result<(), HostError> {
    host.execute(
        "UPDATE sessions SET revoked_at = ?2 WHERE session_hash = ?1 AND revoked_at IS NULL",
        &[session_hash.into(), host.now_ms().into()],
    )
    .await?;
    Ok(())
}

async fn purge_expired(host: &dyn Host, now: i64) -> Result<(), HostError> {
    let now = SqlValue::Integer(now);
    host.execute(
        "DELETE FROM auth_tokens WHERE expires_at <= ?1",
        std::slice::from_ref(&now),
    )
    .await?;
    host.execute("DELETE FROM sessions WHERE expires_at <= ?1", &[now])
        .await?;
    Ok(())
}

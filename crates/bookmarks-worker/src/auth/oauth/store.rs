//! The SQL of the OAuth server: codes, grants (token families) and tokens
//! (`migrations/0004_agent_auth.sql`). Functions take hashes or ids; the
//! raw secrets are made here and returned once, never stored.

use crate::auth::crypto::{hash_hex, random_token};
use crate::auth::pat::{LAST_USED_EVERY_MS, int, text};
use crate::auth::scope::AccessScope;
use crate::host::{Host, HostError, Row, SqlValue};

/// Authorization code lifetime: 10 minutes (OAuth 2.1 maximum).
pub const CODE_TTL_MS: i64 = 10 * 60 * 1000;
/// Access token lifetime: 1 hour.
pub const ACCESS_TTL_MS: i64 = 60 * 60 * 1000;
/// Refresh token lifetime: 30 days, renewed by every rotation.
pub const REFRESH_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// Prefix of OAuth access tokens.
pub const ACCESS_PREFIX: &str = "bkma_";
/// Prefix of OAuth refresh tokens.
pub const REFRESH_PREFIX: &str = "bkmr_";

/// What a code or a grant was consented for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    /// The client.
    pub client_id: String,
    /// Its name as shown on the consent page.
    pub client_name: String,
    /// The granted scope.
    pub scope: AccessScope,
    /// The audience: `<origin>/mcp` or `<origin>/api/v1`.
    pub resource: String,
}

/// A stored authorization code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    /// What the owner consented to.
    pub consent: Consent,
    /// The redirect URI of the authorization request.
    pub redirect_uri: String,
    /// The PKCE S256 challenge.
    pub code_challenge: String,
}

/// The outcome of presenting a code or a refresh token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Use<T> {
    /// First use; now marked used.
    Fresh(T),
    /// Used before: the grant it led to (if any) must be revoked.
    Reused(Option<i64>),
    /// Unknown or expired.
    Unknown,
}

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

/// A new secret with `prefix`.
fn secret(prefix: &str) -> Result<String, HostError> {
    random_token()
        .map(|t| format!("{prefix}{t}"))
        .ok_or(HostError::Storage)
}

/// Store a new code and return it.
///
/// # Errors
/// A storage failure, or no randomness.
pub async fn insert_code(host: &dyn Host, code: &Code) -> Result<String, HostError> {
    let now = host.now_ms();
    purge(host, now).await?;
    let raw = random_token().ok_or(HostError::Storage)?;
    let c = &code.consent;
    host.execute(
        "INSERT INTO oauth_codes (code_hash, client_id, client_name, redirect_uri, \
         code_challenge, scope, resource, created_at, expires_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        &[
            hash_hex(&raw).into(),
            c.client_id.as_str().into(),
            c.client_name.as_str().into(),
            code.redirect_uri.as_str().into(),
            code.code_challenge.as_str().into(),
            c.scope.as_str().into(),
            c.resource.as_str().into(),
            now.into(),
            now.saturating_add(CODE_TTL_MS).into(),
        ],
    )
    .await?;
    Ok(raw)
}

fn consent(row: &Row) -> Option<Consent> {
    Some(Consent {
        client_id: text(row, "client_id")?.to_owned(),
        client_name: text(row, "client_name")?.to_owned(),
        scope: text(row, "scope").and_then(AccessScope::parse)?,
        resource: text(row, "resource")?.to_owned(),
    })
}

/// Use a code: one `UPDATE` marks it used, so two uses cannot both succeed.
///
/// # Errors
/// A storage failure.
pub async fn consume_code(host: &dyn Host, raw: &str) -> Result<Use<Code>, HostError> {
    let hash = hash_hex(raw);
    let now = host.now_ms();
    let rows = host
        .query(
            "UPDATE oauth_codes SET used_at = ?2 \
             WHERE code_hash = ?1 AND used_at IS NULL AND expires_at > ?2 \
             RETURNING client_id, client_name, redirect_uri, code_challenge, scope, resource",
            &[hash.as_str().into(), now.into()],
        )
        .await?;
    if let Some(row) = rows.first() {
        let code = consent(row).and_then(|consent| {
            Some(Code {
                consent,
                redirect_uri: text(row, "redirect_uri")?.to_owned(),
                code_challenge: text(row, "code_challenge")?.to_owned(),
            })
        });
        return Ok(code.map_or(Use::Unknown, Use::Fresh));
    }
    let used = host
        .query(
            "SELECT grant_id FROM oauth_codes WHERE code_hash = ?1 AND used_at IS NOT NULL",
            &[hash.into()],
        )
        .await?;
    Ok(used
        .first()
        .map_or(Use::Unknown, |r| Use::Reused(int(r, "grant_id"))))
}

/// Make the grant of an exchanged code, and link the code to it.
///
/// # Errors
/// A storage failure.
pub async fn create_grant(host: &dyn Host, raw_code: &str, c: &Consent) -> Result<i64, HostError> {
    let rows = host
        .query(
            "INSERT INTO oauth_grants (client_id, client_name, scope, resource, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
            &[
                c.client_id.as_str().into(),
                c.client_name.as_str().into(),
                c.scope.as_str().into(),
                c.resource.as_str().into(),
                host.now_ms().into(),
            ],
        )
        .await?;
    let id = rows
        .first()
        .and_then(|r| int(r, "id"))
        .ok_or(HostError::Storage)?;
    host.execute(
        "UPDATE oauth_codes SET grant_id = ?2 WHERE code_hash = ?1",
        &[hash_hex(raw_code).into(), id.into()],
    )
    .await?;
    Ok(id)
}

/// Issue an access token and a refresh token for a grant.
///
/// # Errors
/// A storage failure, or no randomness.
pub async fn issue(host: &dyn Host, grant_id: i64) -> Result<(String, String), HostError> {
    let now = host.now_ms();
    let access = secret(ACCESS_PREFIX)?;
    let refresh = secret(REFRESH_PREFIX)?;
    for (token, kind, ttl) in [
        (&access, "access", ACCESS_TTL_MS),
        (&refresh, "refresh", REFRESH_TTL_MS),
    ] {
        host.execute(
            "INSERT INTO oauth_tokens (token_hash, grant_id, kind, created_at, expires_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            &[
                hash_hex(token).into(),
                grant_id.into(),
                kind.into(),
                now.into(),
                now.saturating_add(ttl).into(),
            ],
        )
        .await?;
    }
    Ok((access, refresh))
}

/// Use a refresh token (rotation): it is marked used and the live grant
/// returned. A used one reports its grant for revocation.
///
/// # Errors
/// A storage failure.
pub async fn consume_refresh(host: &dyn Host, raw: &str) -> Result<Use<(i64, Consent)>, HostError> {
    if !raw.starts_with(REFRESH_PREFIX) {
        return Ok(Use::Unknown);
    }
    let hash = hash_hex(raw);
    let now = host.now_ms();
    let rows = host
        .query(
            "UPDATE oauth_tokens SET used_at = ?2 \
             WHERE token_hash = ?1 AND kind = 'refresh' AND used_at IS NULL AND expires_at > ?2 \
             AND grant_id IN (SELECT id FROM oauth_grants WHERE revoked_at IS NULL) \
             RETURNING grant_id",
            &[hash.as_str().into(), now.into()],
        )
        .await?;
    if let Some(id) = rows.first().and_then(|r| int(r, "grant_id")) {
        return Ok(grant(host, id).await?.map_or(Use::Unknown, Use::Fresh));
    }
    let used = host
        .query(
            "SELECT grant_id FROM oauth_tokens \
             WHERE token_hash = ?1 AND kind = 'refresh' AND used_at IS NOT NULL",
            &[hash.into()],
        )
        .await?;
    Ok(used
        .first()
        .map_or(Use::Unknown, |r| Use::Reused(int(r, "grant_id"))))
}

async fn grant(host: &dyn Host, id: i64) -> Result<Option<(i64, Consent)>, HostError> {
    let rows = host
        .query(
            "SELECT client_id, client_name, scope, resource FROM oauth_grants \
             WHERE id = ?1 AND revoked_at IS NULL",
            &[id.into()],
        )
        .await?;
    Ok(rows.first().and_then(consent).map(|c| (id, c)))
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

async fn purge(host: &dyn Host, now: i64) -> Result<(), HostError> {
    let now = SqlValue::Integer(now);
    host.execute(
        "DELETE FROM oauth_codes WHERE expires_at <= ?1",
        std::slice::from_ref(&now),
    )
    .await?;
    host.execute("DELETE FROM oauth_tokens WHERE expires_at <= ?1", &[now])
        .await?;
    Ok(())
}

//! [`OwnerAuth`]: the one gate of owner-only API calls. It accepts a
//! browser session (CSRF on unsafe methods), a personal access token, or an
//! OAuth access token bound to the resource of the request.

use bookmarks_tools::{ErrorKind, ToolError};

use crate::auth::oauth::metadata::{challenge_401, challenge_403, resource_of};
use crate::auth::oauth::store as oauth_store;
use crate::auth::scope::AccessScope;
use crate::auth::{OwnerSession, pat};
use crate::host::Host;
use crate::http::{Request, Response};

/// Which credential proved the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    /// The browser session cookie.
    Session,
    /// A personal access token (its row id).
    PersonalToken(i64),
    /// An OAuth access token (its grant id).
    OAuth(i64),
}

/// Proof that the request comes from the owner, and what it may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerAuth {
    /// The scope of the credential (a session has `Write`).
    pub scope: AccessScope,
    /// The credential.
    pub credential: Credential,
}

/// Code of a 401 for a token that was sent and refused.
pub const INVALID_TOKEN: &str = "invalid_token";
/// Code of a 403 for a token without the needed scope.
pub const INSUFFICIENT_SCOPE: &str = "insufficient_scope";

fn invalid_token() -> ToolError {
    ToolError::new(
        ErrorKind::Unauthorized,
        INVALID_TOKEN,
        "The access token is not valid, has expired, was revoked, or is for another resource",
    )
}

impl OwnerAuth {
    /// Check the request's credential.
    ///
    /// - `Authorization: Bearer bkm_…`: a live personal access token.
    /// - `Authorization: Bearer bkma_…`: a live OAuth access token whose
    ///   audience is the resource of this path (`<origin>/mcp` for `/mcp`,
    ///   else `<origin>/api/v1`).
    /// - Else the session cookie; `POST`, `PUT`, `PATCH` and `DELETE` then
    ///   need `X-CSRF-Token`.
    ///
    /// # Errors
    /// 401 `unauthorized` (no credential) or `invalid_token`; 403
    /// `csrf_invalid`; 500 when storage fails.
    pub async fn from_request(host: &dyn Host, req: &Request) -> Result<Self, ToolError> {
        if let Some(header) = req.header("authorization") {
            return Self::bearer(host, req, header).await;
        }
        let Some(session) = OwnerSession::from_request(host, req).await? else {
            return Err(ToolError::unauthorized(
                "This tool needs owner auth: sign in at /login, or send Authorization: Bearer <token>",
            ));
        };
        let safe = matches!(req.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        if !safe && !session.verify_csrf(req.header("x-csrf-token").unwrap_or_default()) {
            return Err(ToolError::new(
                ErrorKind::Forbidden,
                "csrf_invalid",
                "A signed-in write needs the X-CSRF-Token header from the page's csrf-token meta tag",
            ));
        }
        Ok(Self {
            scope: AccessScope::Write,
            credential: Credential::Session,
        })
    }

    async fn bearer(host: &dyn Host, req: &Request, header: &str) -> Result<Self, ToolError> {
        let token = header
            .split_once(' ')
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, t)| t.trim())
            .ok_or_else(invalid_token)?;
        if let Some((id, scope)) = pat::verify(host, token).await? {
            return Ok(Self {
                scope,
                credential: Credential::PersonalToken(id),
            });
        }
        if let Some((grant, consent)) = oauth_store::verify_access(host, token).await?
            && consent.resource == resource_of(req)
        {
            return Ok(Self {
                scope: consent.scope,
                credential: Credential::OAuth(grant),
            });
        }
        Err(invalid_token())
    }

    /// Refuse unless this credential has `needed`.
    ///
    /// # Errors
    /// 403 `insufficient_scope`.
    pub fn require(self, needed: AccessScope) -> Result<Self, ToolError> {
        if self.scope.allows(needed) {
            Ok(self)
        } else {
            Err(ToolError::new(
                ErrorKind::Forbidden,
                INSUFFICIENT_SCOPE,
                "This token is read-only; this tool needs the write scope",
            ))
        }
    }
}

/// Add the `WWW-Authenticate` challenge an auth error needs: a 401 points
/// to the protected resource metadata of the request's resource; a 403
/// `insufficient_scope` names the missing scope.
#[must_use]
pub fn with_challenge(req: &Request, err: &ToolError, res: Response) -> Response {
    match (err.kind, err.code) {
        (ErrorKind::Unauthorized, code) => res.header(
            "www-authenticate",
            challenge_401(req, code == INVALID_TOKEN),
        ),
        (ErrorKind::Forbidden, INSUFFICIENT_SCOPE) => {
            res.header("www-authenticate", challenge_403(req))
        }
        _ => res,
    }
}

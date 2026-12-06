//! The owner-auth seam for write tools (map decision D5).
//!
//! Ticket 02 accepts one credential: `Authorization: Bearer <DEV_OWNER_TOKEN>`,
//! a Worker secret for local development. When the secret is not set, every
//! write is refused. Tickets 05 (human sessions) and 06 (personal access
//! tokens, MCP OAuth) replace [`OwnerAuth::from_request`]; callers only see
//! the [`OwnerAuth`] value, so the change stays inside this module.

use bookmarks_tools::ToolError;
use subtle::ConstantTimeEq;

use crate::host::Host;
use crate::http::Request;

/// Name of the development owner token secret.
pub const DEV_OWNER_TOKEN: &str = "DEV_OWNER_TOKEN";

/// Shortest accepted token: a guessable dev token is refused.
const MIN_TOKEN_LEN: usize = 16;

/// Proof that the request comes from the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerAuth {
    _private: (),
}

impl OwnerAuth {
    /// Check the request's credential.
    ///
    /// # Errors
    /// 401 `unauthorized` when the token is missing or wrong, or when no
    /// owner credential is configured.
    pub fn from_request(host: &dyn Host, req: &Request) -> Result<Self, ToolError> {
        let Some(expected) = host
            .var(DEV_OWNER_TOKEN)
            .filter(|t| t.len() >= MIN_TOKEN_LEN)
        else {
            return Err(ToolError::unauthorized(
                "Writes are disabled: no owner credential is configured on this install",
            ));
        };
        let given = req
            .header("authorization")
            .and_then(|h| {
                h.strip_prefix("Bearer ")
                    .or_else(|| h.strip_prefix("bearer "))
            })
            .map(str::trim);
        let Some(given) = given else {
            return Err(ToolError::unauthorized(
                "This tool needs owner auth: send Authorization: Bearer <token>",
            ));
        };
        if bool::from(given.as_bytes().ct_eq(expected.as_bytes())) {
            Ok(Self { _private: () })
        } else {
            Err(ToolError::unauthorized("The owner token is not valid"))
        }
    }
}

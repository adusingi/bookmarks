//! Where the personal access token comes from: `BOOKMARKS_TOKEN` wins,
//! else the OS keychain entry for the server (service `bookmarks-cli`,
//! account = the server origin, so each server keeps its own token).

use keyring::{Entry, Error as KeyError};

use crate::error::CliError;

/// Environment variable with a token; wins over the keychain.
pub const TOKEN_ENV: &str = "BOOKMARKS_TOKEN";
/// Keychain service name.
pub const KEYCHAIN_SERVICE: &str = "bookmarks-cli";
/// Prefix of personal access tokens.
pub const PAT_PREFIX: &str = "bkm_";

/// Where a token came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `BOOKMARKS_TOKEN`.
    Env,
    /// The OS keychain.
    Keychain,
}

impl Source {
    /// `env` or `keychain`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::Keychain => "keychain",
        }
    }
}

/// A token and its source.
#[derive(Debug, Clone)]
pub struct Token {
    /// The secret.
    pub value: String,
    /// Where it came from.
    pub source: Source,
}

/// The token in `BOOKMARKS_TOKEN`, when set and not empty.
pub fn from_env() -> Option<String> {
    std::env::var(TOKEN_ENV)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// The token for `server`: the environment, else the keychain. A keychain
/// that cannot be used (no Secret Service on a headless Linux) counts as
/// no token; the error's hint then points at `BOOKMARKS_TOKEN`.
pub fn resolve(server: &str) -> Option<Token> {
    if let Some(value) = from_env() {
        return Some(Token {
            value,
            source: Source::Env,
        });
    }
    load(server).ok().flatten().map(|value| Token {
        value,
        source: Source::Keychain,
    })
}

fn entry(server: &str) -> Result<Entry, CliError> {
    Entry::new(KEYCHAIN_SERVICE, server).map_err(keychain_error)
}

/// The stored token for `server`, if any.
///
/// # Errors
/// `keychain_error` when the keychain cannot be read.
pub fn load(server: &str) -> Result<Option<String>, CliError> {
    match entry(server)?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(KeyError::NoEntry) => Ok(None),
        Err(e) => Err(keychain_error(e)),
    }
}

/// Store `token` for `server`.
///
/// # Errors
/// `keychain_error` when the keychain cannot be written.
pub fn store(server: &str, token: &str) -> Result<(), CliError> {
    entry(server)?.set_password(token).map_err(keychain_error)
}

/// Remove the token for `server`. Returns false when there was none.
///
/// # Errors
/// `keychain_error` when the keychain cannot be written.
pub fn remove(server: &str) -> Result<bool, CliError> {
    match entry(server)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(KeyError::NoEntry) => Ok(false),
        Err(e) => Err(keychain_error(e)),
    }
}

fn keychain_error(e: KeyError) -> CliError {
    CliError::local("keychain_error", format!("OS keychain: {e}")).hint(format!(
        "set {TOKEN_ENV} instead (no keychain is needed then); on Linux the keychain is the Secret Service (GNOME Keyring, KWallet)"
    ))
}

/// Check the shape of a pasted token (`bkm_` and 43 URL-safe characters).
///
/// # Errors
/// `usage_error` with a hint.
pub fn check_shape(token: &str) -> Result<(), CliError> {
    let ok = token.strip_prefix(PAT_PREFIX).is_some_and(|rest| {
        rest.len() >= 32
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    });
    if ok {
        Ok(())
    } else {
        Err(
            CliError::usage("That is not a personal access token (bkm_…)").hint(
                "copy the whole token from /admin/tokens; it starts with bkm_ and is shown once",
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_shapes() {
        assert!(check_shape(&format!("bkm_{}", "a".repeat(43))).is_ok());
        assert!(check_shape(&format!("bkm_{}", "A-_9".repeat(11))).is_ok());
        assert!(check_shape("bkm_short").is_err());
        assert!(check_shape(&format!("bkma_{}", "a".repeat(43))).is_err());
        assert!(check_shape(&format!("bkm_{} ", "a".repeat(43))).is_err());
    }
}

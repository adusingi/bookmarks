//! CLI errors: a stable code, a message, a hint, and an exit code.
//!
//! Exit codes are part of the interface (`bookmarks --help`, README):
//!
//! | code | meaning |
//! |------|---------|
//! | 0 | success |
//! | 1 | local failure: a file or the keychain (or a bug) |
//! | 2 | usage error: unknown command or flag, missing value |
//! | 3 | auth: no token, a wrong/expired/revoked token, or a read-only token on a write |
//! | 4 | not found |
//! | 5 | invalid input or conflict (the server refused the values) |
//! | 6 | rate limited: wait and retry |
//! | 7 | network or server error |

use serde::Serialize;

/// Exit code: success.
pub const EXIT_OK: u8 = 0;
/// Exit code: local failure (files, keychain) or a bug.
pub const EXIT_LOCAL: u8 = 1;
/// Exit code: usage error (clap uses 2 too).
pub const EXIT_USAGE: u8 = 2;
/// Exit code: no token or a refused token.
pub const EXIT_AUTH: u8 = 3;
/// Exit code: the bookmark, category or route does not exist.
pub const EXIT_NOT_FOUND: u8 = 4;
/// Exit code: invalid input or conflict.
pub const EXIT_INVALID: u8 = 5;
/// Exit code: rate limited.
pub const EXIT_RATE_LIMITED: u8 = 6;
/// Exit code: network or server error.
pub const EXIT_NETWORK: u8 = 7;

/// A failed command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CliError {
    /// Stable machine-readable code: the server's code (`not_found`,
    /// `invalid_url`, `conflict`, `invalid_token`…) or a CLI code
    /// (`usage_error`, `no_token`, `network_error`, `keychain_error`…).
    pub code: String,
    /// What went wrong, in plain words.
    pub message: String,
    /// How to fix it, with a command to run when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// The HTTP status, when the server answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// The URL a batch save failed on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The process exit code.
    #[serde(skip)]
    pub exit: u8,
}

impl CliError {
    /// An error with this exit code, code and message.
    pub fn new(exit: u8, code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            hint: None,
            status: None,
            url: None,
            exit,
        }
    }

    /// Exit 2, `usage_error`.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(EXIT_USAGE, "usage_error", message)
    }

    /// Exit 1, a local failure with this code.
    pub fn local(code: &str, message: impl Into<String>) -> Self {
        Self::new(EXIT_LOCAL, code, message)
    }

    /// Exit 7, `network_error`.
    pub fn network(message: impl Into<String>) -> Self {
        Self::new(EXIT_NETWORK, "network_error", message)
            .hint("check --server and your connection, then retry")
    }

    /// Exit 3, `no_token`: a write needs a token and none is set.
    pub fn no_token(server: &str) -> Self {
        Self::new(
            EXIT_AUTH,
            "no_token",
            format!("This command needs a personal access token for {server}"),
        )
        .hint(format!(
            "create one at {server}/admin/tokens (scope write), then: bookmarks login --with-token < token.txt, or set BOOKMARKS_TOKEN"
        ))
    }

    /// The error envelope of an HTTP answer: the exit code follows the status.
    pub fn from_status(status: u16, code: &str, message: &str, server: &str) -> Self {
        let exit = match status {
            401 | 403 => EXIT_AUTH,
            404 | 405 => EXIT_NOT_FOUND,
            400 | 409 | 413 | 422 => EXIT_INVALID,
            429 => EXIT_RATE_LIMITED,
            _ => EXIT_NETWORK,
        };
        let hint = match (status, code) {
            (403, "insufficient_scope") => Some(format!(
                "this token is read-only; create a write token at {server}/admin/tokens"
            )),
            (401 | 403, _) => Some(format!(
                "create a token at {server}/admin/tokens, then: bookmarks login --with-token < token.txt"
            )),
            (404, "not_found") => {
                Some("see what exists: bookmarks list, bookmarks categories list".to_owned())
            }
            (409, _) => Some("pick another name or slug: bookmarks categories list".to_owned()),
            (429, _) => Some("wait a minute, then retry".to_owned()),
            (500..=599, _) => Some("the server failed; retry later".to_owned()),
            _ => None,
        };
        let mut err = Self::new(exit, code, message);
        err.hint = hint;
        err.status = Some(status);
        err
    }

    /// Add how to fix it.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Name the URL this error is about (batch save).
    #[must_use]
    pub fn for_url(mut self, url: &str) -> Self {
        self.url = Some(url.to_owned());
        self
    }

    /// True when retrying other calls now cannot work either (batch save
    /// stops): a refused token or the rate limit.
    pub const fn stops_batch(&self) -> bool {
        matches!(self.exit, EXIT_AUTH | EXIT_RATE_LIMITED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_exit_codes() {
        let s = "https://b.example";
        let exit = |status, code| CliError::from_status(status, code, "x", s).exit;
        assert_eq!(exit(401, "invalid_token"), EXIT_AUTH);
        assert_eq!(exit(403, "insufficient_scope"), EXIT_AUTH);
        assert_eq!(exit(404, "not_found"), EXIT_NOT_FOUND);
        assert_eq!(exit(400, "invalid_url"), EXIT_INVALID);
        assert_eq!(exit(409, "conflict"), EXIT_INVALID);
        assert_eq!(exit(413, "payload_too_large"), EXIT_INVALID);
        assert_eq!(exit(429, "rate_limited"), EXIT_RATE_LIMITED);
        assert_eq!(exit(500, "internal_error"), EXIT_NETWORK);
        assert_eq!(exit(502, "upstream_error"), EXIT_NETWORK);
        let scope = CliError::from_status(403, "insufficient_scope", "x", s);
        assert!(scope.hint.is_some_and(|h| h.contains("read-only")));
    }
}

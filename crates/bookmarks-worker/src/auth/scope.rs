//! What an owner credential may do: `read` or `write` (write implies read).

/// The scope of a credential. Personal access tokens and OAuth grants have
/// one; a browser session is always [`AccessScope::Write`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccessScope {
    /// Read tools only (they are public today; the scope exists so a token
    /// can be handed to an agent that must never change anything).
    Read,
    /// Read and write tools.
    Write,
}

impl AccessScope {
    /// `read` or `write`: the stored form and the PAT scope name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }

    /// The stored form back.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            _ => None,
        }
    }

    /// The OAuth `scope` string of a grant: `read` or `read write`.
    #[must_use]
    pub const fn oauth_scope(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "read write",
        }
    }

    /// The scope an OAuth `scope` parameter asks for. Missing or empty asks
    /// for everything in `scopes_supported` (`write`, which implies read),
    /// as MCP clients do without a challenge. `offline_access` is accepted
    /// and ignored (refresh tokens are always issued). `None`: an unknown
    /// scope (`invalid_scope`).
    #[must_use]
    pub fn from_oauth(value: Option<&str>) -> Option<Self> {
        let mut best = None;
        for word in value.unwrap_or_default().split_ascii_whitespace() {
            let scope = match word {
                "read" => Self::Read,
                "write" => Self::Write,
                "offline_access" => continue,
                _ => return None,
            };
            best = best.max(Some(scope));
        }
        Some(best.unwrap_or(Self::Write))
    }

    /// True when a credential with this scope may do what `needed` asks.
    #[must_use]
    pub fn allows(self, needed: Self) -> bool {
        self >= needed
    }
}

#[cfg(test)]
mod tests {
    use super::AccessScope::{Read, Write};
    use super::*;

    #[test]
    fn oauth_scopes() {
        assert_eq!(AccessScope::from_oauth(None), Some(Write));
        assert_eq!(AccessScope::from_oauth(Some("read")), Some(Read));
        assert_eq!(AccessScope::from_oauth(Some("read write")), Some(Write));
        assert_eq!(
            AccessScope::from_oauth(Some("offline_access read")),
            Some(Read)
        );
        assert_eq!(AccessScope::from_oauth(Some("admin")), None);
        assert!(Write.allows(Read) && !Read.allows(Write));
        assert_eq!(AccessScope::parse(Read.as_str()), Some(Read));
    }
}

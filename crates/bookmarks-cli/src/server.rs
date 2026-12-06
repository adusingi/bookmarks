//! The server origin: `--server`, `BOOKMARKS_SERVER`, or the default.

use reqwest::Url;

use crate::error::CliError;

/// The server when neither `--server` nor `BOOKMARKS_SERVER` is set.
pub const DEFAULT_SERVER: &str = "https://bookmarks.mobayilo.com";

/// `raw` as an origin without a trailing slash (`https://host[:port]`).
///
/// Plain `http` is allowed only for loopback hosts (`wrangler dev`), so a
/// token never crosses the network unencrypted.
///
/// # Errors
/// `usage_error` for anything that is not an http(s) origin.
pub fn normalize(raw: &str) -> Result<String, CliError> {
    let hint = "use an origin such as https://bookmarks.mobayilo.com or http://localhost:8787";
    let url = Url::parse(raw.trim())
        .map_err(|e| CliError::usage(format!("--server {raw:?} is not a URL: {e}")).hint(hint))?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    match url.scheme() {
        "https" => {}
        "http" if loopback => {}
        "http" => {
            return Err(CliError::usage(format!(
                "--server {raw:?} uses plain http; only localhost may (tokens must not travel unencrypted)"
            ))
            .hint(hint));
        }
        other => {
            return Err(
                CliError::usage(format!("--server must be http(s), got {other}:")).hint(hint),
            );
        }
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err(CliError::usage(format!(
            "--server {raw:?} must be an origin without a path (Bookmarks serves from the root)"
        ))
        .hint(hint));
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_are_normalized() {
        assert_eq!(normalize(DEFAULT_SERVER).unwrap(), DEFAULT_SERVER);
        assert_eq!(
            normalize("https://bookmarks.example/").unwrap(),
            "https://bookmarks.example"
        );
        assert_eq!(
            normalize("http://localhost:8787").unwrap(),
            "http://localhost:8787"
        );
        assert_eq!(
            normalize("http://127.0.0.1:8787/").unwrap(),
            "http://127.0.0.1:8787"
        );
    }

    #[test]
    fn unsafe_or_odd_servers_are_refused() {
        for bad in [
            "http://bookmarks.example",
            "ftp://bookmarks.example",
            "https://bookmarks.example/app",
            "bookmarks.example",
            "https://bookmarks.example/?x=1",
        ] {
            assert_eq!(normalize(bad).unwrap_err().code, "usage_error", "{bad}");
        }
    }
}

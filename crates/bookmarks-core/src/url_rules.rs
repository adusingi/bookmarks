//! URL rules: validation, the display domain, and which enrichment path a URL
//! takes (YouTube oEmbed, a social-media metadata API, or the page's own HTML).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::Error;

/// Longest accepted URL, in UTF-8 bytes. The TS code had no limit; this one
/// only bounds input size and is far above any real bookmark URL.
pub const MAX_URL_BYTES: usize = 8192;

/// Check that `url` is an absolute `http`/`https` URL of at most
/// [`MAX_URL_BYTES`]. `field` names the input field in the error.
///
/// The URL is checked, not normalised: callers store the string as given,
/// because the slug hashes the exact string (D6).
///
/// # Errors
/// [`Error::UrlTooLong`], [`Error::InvalidUrl`] or
/// [`Error::UnsupportedUrlScheme`].
pub fn validate_url(field: &'static str, url: &str) -> Result<(), Error> {
    if url.len() > MAX_URL_BYTES {
        return Err(Error::UrlTooLong {
            field,
            max: MAX_URL_BYTES,
        });
    }
    let parsed = Url::parse(url).map_err(|_| Error::InvalidUrl { field })?;
    match parsed.scheme() {
        "http" | "https" if parsed.host_str().is_some_and(|h| !h.is_empty()) => Ok(()),
        "http" | "https" => Err(Error::InvalidUrl { field }),
        _ => Err(Error::UnsupportedUrlScheme { field }),
    }
}

/// The URL's host without a leading `www.`, used as the last-resort title.
/// Same as the TS `domain()`: a URL that does not parse is returned as is,
/// and a URL without a host gives an empty string.
#[must_use]
pub fn domain(url: &str) -> String {
    match Url::parse(url) {
        Ok(parsed) => {
            let host = parsed.host_str().unwrap_or("");
            host.strip_prefix("www.").unwrap_or(host).to_owned()
        }
        Err(_) => url.to_owned(),
    }
}

/// How a saved URL gets its title and description.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EnrichmentPath {
    /// A YouTube video: the metadata API, then YouTube oEmbed, then the page.
    Youtube,
    /// Another social-media page: the metadata API, then the page.
    Social,
    /// Any other page: its own HTML.
    Web,
}

const SOCIAL_HOSTS: [&str; 8] = [
    "youtube.com",
    "youtu.be",
    "tiktok.com",
    "instagram.com",
    "twitter.com",
    "x.com",
    "facebook.com",
    "fb.watch",
];

fn host_is(host: &str, domain: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|rest| rest.ends_with('.'))
}

fn is_video_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn youtube_video(parsed: &Url, host: &str) -> bool {
    let path = parsed.path();
    if host_is(host, "youtu.be") {
        return path
            .strip_prefix('/')
            .and_then(|p| p.split('/').next())
            .is_some_and(is_video_id);
    }
    if !host_is(host, "youtube.com") {
        return false;
    }
    if path == "/watch" {
        return parsed
            .query_pairs()
            .any(|(k, v)| k == "v" && is_video_id(&v));
    }
    path.strip_prefix("/shorts/")
        .and_then(|p| p.split('/').next())
        .is_some_and(is_video_id)
}

/// Pick the enrichment path from the URL's host (and, for YouTube, its path).
///
/// The TS code matched regexes anywhere in the string, so `netflix.com`
/// ("…x.com"), `dropbox.com` and `?ref=youtube.com` counted as social. This
/// version matches the host (or a subdomain of it). See the crate README.
#[must_use]
pub fn enrichment_path(url: &str) -> EnrichmentPath {
    let Ok(parsed) = Url::parse(url) else {
        return EnrichmentPath::Web;
    };
    let Some(host) = parsed.host_str() else {
        return EnrichmentPath::Web;
    };
    if !SOCIAL_HOSTS.iter().any(|d| host_is(host, d)) {
        return EnrichmentPath::Web;
    }
    if youtube_video(&parsed, host) {
        EnrichmentPath::Youtube
    } else {
        EnrichmentPath::Social
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_scheme_and_length() {
        assert!(validate_url("url", "https://example.com/a?b#c").is_ok());
        assert_eq!(
            validate_url("url", "mailto:a@b.c").map_err(|e| e.code()),
            Err("unsupported_url_scheme")
        );
        assert_eq!(
            validate_url("url", "nope").map_err(|e| e.code()),
            Err("invalid_url")
        );
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_BYTES));
        assert_eq!(
            validate_url("url", &long).map_err(|e| e.code()),
            Err("url_too_long")
        );
    }

    #[test]
    fn host_matching_is_exact() {
        assert!(host_is("www.x.com", "x.com"));
        assert!(!host_is("netflix.com", "x.com"));
        assert_eq!(
            enrichment_path("https://www.netflix.com/"),
            EnrichmentPath::Web
        );
    }
}

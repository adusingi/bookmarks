//! OAuth clients: Client ID Metadata Documents (an `https` URL as
//! `client_id`, fetched and cached) and Dynamically Registered clients
//! (`bkmc_…`). Redirect URIs match exactly, except the port of a loopback
//! `http` URI (OAuth 2.1 §8.4.2).

use serde::Deserialize;
use url::{Host as UrlHost, Url};

use crate::auth::pat::{int, text};
use crate::host::{Host, HostError, Outbound};

/// A CIMD copy younger than this is used without a new fetch.
pub const CIMD_CACHE_MS: i64 = 10 * 60 * 1000;
/// Largest metadata document read.
const CIMD_MAX_BYTES: usize = 16 * 1024;
/// Most redirect URIs one client may have.
pub const MAX_REDIRECT_URIS: usize = 10;
/// Longest client id, redirect URI or name kept.
pub const MAX_URI_LEN: usize = 2048;
const MAX_NAME_CHARS: usize = 100;

/// A client the authorization server knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// The `client_id`.
    pub client_id: String,
    /// The name shown on the consent page.
    pub client_name: String,
    /// The registered redirect URIs.
    pub redirect_uris: Vec<String>,
    /// SHA-256 of the client secret of a confidential DCR client.
    pub secret_hash: Option<String>,
}

impl Client {
    /// True when `uri` is one of the registered redirect URIs.
    #[must_use]
    pub fn allows_redirect(&self, uri: &str) -> bool {
        self.redirect_uris.iter().any(|r| redirect_matches(r, uri))
    }
}

/// Why a client was refused (the authorize page says it; no redirect).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError {
    /// No such client, or its metadata document is not valid.
    Invalid(&'static str),
    /// Storage failed.
    Storage,
}

impl From<HostError> for ClientError {
    fn from(_: HostError) -> Self {
        Self::Storage
    }
}

/// Exact match, or the same loopback `http` URI with another port.
#[must_use]
pub fn redirect_matches(registered: &str, given: &str) -> bool {
    if registered == given {
        return true;
    }
    let (Ok(a), Ok(b)) = (Url::parse(registered), Url::parse(given)) else {
        return false;
    };
    is_loopback(&a)
        && a.scheme() == "http"
        && b.scheme() == "http"
        && a.host() == b.host()
        && a.path() == b.path()
        && a.query() == b.query()
        && b.fragment().is_none()
        && b.username().is_empty()
        && b.password().is_none()
}

/// `127.0.0.1`, `[::1]` or `localhost`.
#[must_use]
pub fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(UrlHost::Ipv4(ip)) => ip.is_loopback(),
        Some(UrlHost::Ipv6(ip)) => ip.is_loopback(),
        Some(UrlHost::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        None => false,
    }
}

/// A redirect URI a client may register: `https`, `http` on loopback, or a
/// private-use scheme of a native app (`com.example.app:/cb`); never a
/// fragment, credentials, or `javascript:`/`data:`-like schemes.
#[must_use]
pub fn valid_redirect_uri(uri: &str) -> bool {
    let Ok(url) = Url::parse(uri) else {
        return false;
    };
    if uri.len() > MAX_URI_LEN
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    match url.scheme() {
        "https" => url.host().is_some(),
        "http" => is_loopback(&url),
        "javascript" | "data" | "file" | "blob" | "vbscript" | "about" | "ftp" | "ws" | "wss" => {
            false
        }
        // Private-use schemes must contain a dot (RFC 8252 §7.1).
        scheme => scheme.contains('.'),
    }
}

/// Clean a client-supplied name for display.
#[must_use]
pub fn clean_name(name: Option<&str>) -> String {
    let name: String = name
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "Unnamed client".to_owned()
    } else {
        name.to_owned()
    }
}

/// Find `client_id`: a CIMD URL (cached, else fetched) or a DCR client.
///
/// # Errors
/// [`ClientError`].
pub async fn find(host: &dyn Host, client_id: &str) -> Result<Client, ClientError> {
    let cimd = client_id.starts_with("https://");
    if cimd && cimd_url(client_id).is_none() {
        return Err(ClientError::Invalid(
            "client_id is not a valid metadata document URL",
        ));
    }
    let rows = host
        .query(
            "SELECT client_name, redirect_uris, secret_hash, fetched_at FROM oauth_clients \
             WHERE client_id = ?1",
            &[client_id.into()],
        )
        .await?;
    if let Some(row) = rows.first() {
        let fresh = int(row, "fetched_at").is_some_and(|t| host.now_ms() - t < CIMD_CACHE_MS);
        if !cimd || fresh {
            return stored(client_id, row).ok_or(ClientError::Storage);
        }
    }
    if cimd {
        return fetch_cimd(host, client_id).await;
    }
    Err(ClientError::Invalid("unknown client_id"))
}

fn stored(client_id: &str, row: &crate::host::Row) -> Option<Client> {
    Some(Client {
        client_id: client_id.to_owned(),
        client_name: text(row, "client_name")?.to_owned(),
        redirect_uris: serde_json::from_str(text(row, "redirect_uris")?).ok()?,
        secret_hash: text(row, "secret_hash").map(str::to_owned),
    })
}

/// A client id URL per the CIMD draft: `https`, a path, a DNS host (no IP
/// literal, no `localhost`: SSRF), no credentials, fragment or dot segments.
fn cimd_url(client_id: &str) -> Option<Url> {
    let url = Url::parse(client_id).ok()?;
    let ok = url.scheme() == "https"
        && url.as_str() == client_id
        && client_id.len() <= MAX_URI_LEN
        && url.path() != "/"
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && matches!(url.host(), Some(UrlHost::Domain(d)) if d.contains('.') && !is_loopback(&url));
    ok.then_some(url)
}

#[derive(Deserialize)]
struct Document {
    client_id: String,
    client_name: Option<String>,
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
    client_secret: Option<serde_json::Value>,
}

async fn fetch_cimd(host: &dyn Host, client_id: &str) -> Result<Client, ClientError> {
    let req = Outbound::get(client_id, 5_000, CIMD_MAX_BYTES).header("accept", "application/json");
    let invalid = ClientError::Invalid("the client metadata document could not be used");
    let res = host.fetch(&req).await.map_err(|_| invalid)?;
    if res.status != 200 || res.truncated {
        return Err(invalid);
    }
    let doc: Document = serde_json::from_slice(&res.body).map_err(|_| invalid)?;
    let public = doc
        .token_endpoint_auth_method
        .as_deref()
        .is_none_or(|m| m == "none");
    let valid = doc.client_id == client_id
        && public
        && doc.client_secret.is_none()
        && doc
            .client_name
            .as_deref()
            .is_some_and(|n| !n.trim().is_empty())
        && !doc.redirect_uris.is_empty()
        && doc.redirect_uris.len() <= MAX_REDIRECT_URIS
        && doc.redirect_uris.iter().all(|u| valid_redirect_uri(u));
    if !valid {
        return Err(invalid);
    }
    let client = Client {
        client_id: client_id.to_owned(),
        client_name: clean_name(doc.client_name.as_deref()),
        redirect_uris: doc.redirect_uris,
        secret_hash: None,
    };
    save(host, &client, "cimd").await?;
    Ok(client)
}

/// Insert or refresh a client row.
///
/// # Errors
/// A storage failure.
pub async fn save(host: &dyn Host, client: &Client, kind: &str) -> Result<(), HostError> {
    let uris = serde_json::to_string(&client.redirect_uris).map_err(|_| HostError::Storage)?;
    let now = host.now_ms();
    host.execute(
        "INSERT INTO oauth_clients \
         (client_id, kind, client_name, redirect_uris, secret_hash, created_at, fetched_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) \
         ON CONFLICT (client_id) DO UPDATE SET client_name = ?3, redirect_uris = ?4, fetched_at = ?6",
        &[
            client.client_id.as_str().into(),
            kind.into(),
            client.client_name.as_str().into(),
            uris.into(),
            client.secret_hash.clone().into(),
            now.into(),
        ],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects() {
        assert!(redirect_matches("https://a.test/cb", "https://a.test/cb"));
        assert!(!redirect_matches("https://a.test/cb", "https://a.test/cb2"));
        assert!(!redirect_matches(
            "https://a.test:1/cb",
            "https://a.test:2/cb"
        ));
        assert!(redirect_matches(
            "http://127.0.0.1/cb",
            "http://127.0.0.1:5000/cb"
        ));
        assert!(redirect_matches(
            "http://localhost:3000/cb",
            "http://localhost:6274/cb"
        ));
        assert!(!redirect_matches(
            "http://localhost:3000/cb",
            "http://localhost:3000/x"
        ));
        assert!(!redirect_matches(
            "http://localhost/cb",
            "http://127.0.0.1/cb"
        ));
        assert!(valid_redirect_uri(
            "https://claude.ai/api/mcp/auth_callback"
        ));
        assert!(valid_redirect_uri("http://[::1]:8080/cb"));
        assert!(valid_redirect_uri("com.example.app:/oauth"));
        for bad in [
            "http://evil.test/cb",
            "https://a.test/cb#x",
            "javascript:alert(1)",
            "https://u:p@a.test/cb",
            "myapp:/cb",
        ] {
            assert!(!valid_redirect_uri(bad), "{bad}");
        }
    }

    #[test]
    fn cimd_urls() {
        assert!(cimd_url("https://app.example.com/oauth/client.json").is_some());
        for bad in [
            "https://app.example.com/",
            "https://127.0.0.1/c.json",
            "https://localhost/c.json",
            "https://app.example.com/a/../c.json",
            "https://app.example.com:8443/c.json",
            "http://app.example.com/c.json",
        ] {
            assert!(cimd_url(bad).is_none(), "{bad}");
        }
    }
}

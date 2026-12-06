//! Client ID Metadata Documents (draft-ietf-oauth-client-id-metadata-document-00):
//! an `https` URL as `client_id`, fetched (5 s, 16 KiB, public addresses
//! only via `global_fetch_strictly_public`) and checked before use.

use serde::Deserialize;
use url::{Host as UrlHost, Url};

use super::client::{
    Client, ClientError, MAX_REDIRECT_URIS, MAX_URI_LEN, clean_name, is_loopback, save,
    valid_redirect_uri,
};
use crate::host::{Host, Outbound};

/// Largest metadata document read.
const CIMD_MAX_BYTES: usize = 16 * 1024;

/// A client id URL per the CIMD draft: `https`, a path, a DNS host (no IP
/// literal, no `localhost`: SSRF), no credentials, fragment or dot segments.
pub(super) fn cimd_url(client_id: &str) -> Option<Url> {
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

pub(super) async fn fetch_cimd(host: &dyn Host, client_id: &str) -> Result<Client, ClientError> {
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

#[cfg(test)]
mod tests {
    use super::*;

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

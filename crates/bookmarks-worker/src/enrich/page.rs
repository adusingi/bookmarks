//! Title and description from the page's own HTML, and from metadata
//! services for YouTube and social links (moved from `agent/parser.ts`).

use bookmarks_core::limits::MAX_HTML_BYTES;
use bookmarks_core::{
    EnrichmentPath, domain, enrichment_path, parse_html_metadata, truncate_description,
};
use serde::Deserialize;

use crate::host::{Host, HostError, Outbound};

/// Timeout of each metadata request (same as the bot).
pub const FETCH_TIMEOUT_MS: u32 = 10_000;
/// Largest metadata-service response read (JSON is small).
const SERVICE_MAX_BYTES: usize = 64 * 1024;

/// Metadata found for a URL, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The title (never empty: the URL's domain at worst).
    pub title: String,
    /// The description, at most 1000 UTF-16 units.
    pub description: Option<String>,
    /// `metadata_api`, `youtube_oembed`, `page` or `domain`.
    pub source: &'static str,
}

#[derive(Deserialize)]
struct ServiceReply {
    title: Option<String>,
    description: Option<String>,
    author_name: Option<String>,
}

async fn service_json(host: &dyn Host, req: &Outbound) -> Option<ServiceReply> {
    let res = host.fetch(req).await.ok()?;
    if !res.ok() || res.truncated {
        return None;
    }
    serde_json::from_slice(&res.body).ok()
}

fn query(base: &str, pairs: &[(&str, &str)]) -> String {
    let q = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(pairs)
        .finish();
    format!("{base}?{q}")
}

/// Supadata metadata API (needs `SUPADATA_API_KEY`).
async fn supadata(host: &dyn Host, url: &str) -> Option<Found> {
    let key = host.var("SUPADATA_API_KEY")?;
    let endpoint = query("https://api.supadata.ai/v1/metadata", &[("url", url)]);
    let req = Outbound::get(endpoint, FETCH_TIMEOUT_MS, SERVICE_MAX_BYTES).header("x-api-key", key);
    let reply = service_json(host, &req).await?;
    let title = reply.title.filter(|t| !t.is_empty())?;
    Some(Found {
        title,
        description: truncate_description(reply.description.as_deref()),
        source: "metadata_api",
    })
}

/// YouTube oEmbed (no key).
async fn youtube_oembed(host: &dyn Host, url: &str) -> Option<Found> {
    let endpoint = query(
        "https://www.youtube.com/oembed",
        &[("url", url), ("format", "json")],
    );
    let req = Outbound::get(endpoint, FETCH_TIMEOUT_MS, SERVICE_MAX_BYTES);
    let reply = service_json(host, &req).await?;
    let title = reply.title.filter(|t| !t.is_empty())?;
    Some(Found {
        title,
        description: reply
            .author_name
            .filter(|a| !a.is_empty())
            .map(|a| format!("YouTube video by {a}")),
        source: "youtube_oembed",
    })
}

/// Fetch the page (at most [`MAX_HTML_BYTES`]) and parse its `<head>`.
async fn page(host: &dyn Host, url: &str, notes: &mut Vec<String>) -> Option<Found> {
    let req =
        Outbound::get(url, FETCH_TIMEOUT_MS, MAX_HTML_BYTES).header("user-agent", "Mozilla/5.0");
    let res = match host.fetch(&req).await {
        Ok(res) => res,
        Err(HostError::Timeout) => {
            notes.push(format!(
                "The page did not answer within {} s; the title is the domain.",
                FETCH_TIMEOUT_MS / 1000
            ));
            return None;
        }
        Err(_) => {
            notes.push("The page could not be fetched; the title is the domain.".to_owned());
            return None;
        }
    };
    if !res.ok() {
        notes.push(format!(
            "The page answered HTTP {}; the title is the domain.",
            res.status
        ));
        return None;
    }
    if res.truncated {
        notes.push(format!(
            "The page is larger than {} KiB; only its first {} KiB were read for metadata.",
            MAX_HTML_BYTES / 1024,
            MAX_HTML_BYTES / 1024
        ));
    }
    let html = String::from_utf8_lossy(&res.body);
    let meta = parse_html_metadata(&html, url);
    Some(Found {
        title: meta.title,
        description: truncate_description(meta.description.as_deref()),
        source: "page",
    })
}

/// Find a title and description for `url`, as the bot did: a metadata
/// service first for YouTube and social links, then the page, then the
/// domain. Never fails; `notes` collects what did not work.
pub async fn lookup(host: &dyn Host, url: &str, notes: &mut Vec<String>) -> Found {
    let path = enrichment_path(url);
    if path != EnrichmentPath::Web {
        let mut found = supadata(host, url).await;
        if found.is_none() && path == EnrichmentPath::Youtube {
            found = youtube_oembed(host, url).await;
        }
        if let Some(found) = found {
            return found;
        }
    }
    if let Some(found) = page(host, url, notes).await {
        return found;
    }
    Found {
        title: domain(url),
        description: None,
        source: "domain",
    }
}

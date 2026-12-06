//! The agent discovery documents: the UTCP manual (`/utcp`), the A2A agent
//! card (`/.well-known/agent-card.json`) and `/llms.txt`. Each is built by
//! [`bookmarks_tools::agents`] from the registry, with URLs on the
//! request's own origin. Public, open CORS, cached for an hour, and counted
//! against the API rate limit like `/api/v1` and `/mcp`.

use bookmarks_tools::agents::{
    AGENT_CARD_PATH, LLMS_PATH, UTCP_PATH, agent_card, llms_txt, utcp_manual,
};

use crate::api::{error_response, rate_limited};
use crate::host::Host;
use crate::http::{Request, Response};

/// True for the paths this module answers.
#[must_use]
pub fn is_document_path(path: &str) -> bool {
    [UTCP_PATH, AGENT_CARD_PATH, LLMS_PATH].contains(&path)
}

/// Answer a discovery document route (the caller checked [`is_document_path`]).
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let res = match req.method.as_str() {
        "OPTIONS" => Response::empty(204)
            .header("access-control-allow-methods", "GET, HEAD, OPTIONS")
            .header("access-control-allow-headers", "Content-Type")
            .header("access-control-max-age", "86400"),
        "GET" | "HEAD" => {
            // A rate-limiter failure lets the call through (the host logged it).
            if host.rate_limit(req.client_ip()).await.unwrap_or(true) {
                document(req)
            } else {
                error_response(&rate_limited())
            }
        }
        _ => Response::empty(405).header("allow", "GET, HEAD, OPTIONS"),
    };
    res.header("access-control-allow-origin", "*")
}

fn document(req: &Request) -> Response {
    let origin = req.url.origin().ascii_serialization();
    let res = match req.url.path() {
        UTCP_PATH => Response::json(200, &utcp_manual(&origin)),
        AGENT_CARD_PATH => Response::json(200, &agent_card(&origin)),
        _ => Response::empty(200)
            .header("content-type", "text/plain; charset=utf-8")
            .with_body(llms_txt(&origin).into_bytes()),
    };
    res.header("cache-control", "public, max-age=3600")
}

//! The old `/api/*` routes (decision D6). Reads keep their exact JSON; the
//! old write routes answer 410 Gone with a pointer to `/api/v1`. The old
//! routes had no CORS headers, and these have none either.

mod board;
pub mod collate;
pub mod js;
mod location;
mod weather;

use crate::host::Host;
use crate::http::{Request, Response};

pub use board::old_error;

/// What answers a legacy path.
enum Legacy {
    Resources,
    Categories,
    Weather,
    Location,
    /// A removed route, with the message that points to its replacement.
    Gone(&'static str),
}

fn classify(method: &str, path: &str) -> Option<Legacy> {
    let one_segment = |prefix: &str| {
        path.strip_prefix(prefix)
            .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
    };
    let get = method == "GET" || method == "HEAD";
    Some(match path {
        "/api/resources" if get => Legacy::Resources,
        "/api/categories" if get => Legacy::Categories,
        "/api/weather" if get => Legacy::Weather,
        "/api/location" if get => Legacy::Location,
        "/api/resources" => Legacy::Gone(
            "Gone: save bookmarks with POST /api/v1/bookmarks (see /api/v1/openapi.json)",
        ),
        "/api/categories" => Legacy::Gone(
            "Gone: create categories with POST /api/v1/categories (see /api/v1/openapi.json)",
        ),
        "/api/admin/login" | "/api/admin/logout" => {
            Legacy::Gone("Gone: the admin sign-in moved (see /api/v1/openapi.json)")
        }
        _ if one_segment("/api/resources/") => Legacy::Gone(
            "Gone: use /api/v1/bookmarks/{id} with PATCH or DELETE (see /api/v1/openapi.json)",
        ),
        _ if one_segment("/api/categories/") => {
            Legacy::Gone("Gone: use PATCH /api/v1/categories/{id} (see /api/v1/openapi.json)")
        }
        _ => return None,
    })
}

/// True when `path` is a legacy route (any method).
#[must_use]
pub fn is_legacy(path: &str) -> bool {
    classify("GET", path).is_some() || classify("POST", path).is_some()
}

/// Answer a legacy route. The caller checked [`is_legacy`] and the rate limit.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    match classify(&req.method, req.url.path()) {
        Some(Legacy::Resources) => board::resources(host, req).await,
        Some(Legacy::Categories) => board::categories(host).await,
        Some(Legacy::Weather) => weather::weather(host, req).await,
        Some(Legacy::Location) => location::location(host, req).await,
        Some(Legacy::Gone(message)) => {
            old_error(410, message).header("link", "</api/v1/openapi.json>; rel=\"service-desc\"")
        }
        // The path is legacy (the caller checked), so only the method is wrong.
        None => old_error(405, "Method not allowed").header("allow", "GET"),
    }
}

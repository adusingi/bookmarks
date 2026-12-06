//! The HTML pages (ticket 03): askama templates rendered by the Worker, with
//! the old app's markup and class names. The CSS, fonts and the small
//! browser script come from `web/` (Vite) and are served by Workers Static
//! Assets, not by this code.
//!
//! - `/`: the public board ([`board`]).
//! - `/admin`: the owner's admin ([`admin`]), behind the page-owner check.

pub mod admin;
pub mod board;
pub mod format;
pub mod theme;

use askama::Template;

use crate::auth;
use crate::host::Host;
use crate::http::{Request, Response};

/// Answer `req` when it is a page; `None` for every other path.
pub async fn handle(host: &dyn Host, req: &Request) -> Option<Response> {
    let path = req.url.path();
    if !matches!(path, "/" | "/admin") {
        return None;
    }
    if !matches!(req.method.as_str(), "GET" | "HEAD") {
        return Some(
            text(405, "Method not allowed\n")
                .header("allow", "GET, HEAD")
                .header("cache-control", "no-store"),
        );
    }
    Some(if path == "/" {
        board_page(host, req).await
    } else {
        admin_page(host, req).await
    })
}

async fn board_page(host: &dyn Host, req: &Request) -> Response {
    match board::page(host, req).await {
        Ok(page) => html(&page).header("cache-control", "no-cache"),
        Err(_) => server_error(),
    }
}

async fn admin_page(host: &dyn Host, req: &Request) -> Response {
    let Some(session) = auth::page_owner(host, req).await else {
        return auth::login_redirect(req);
    };
    match admin::page(host, session.csrf_token()).await {
        Ok(page) => html(&page)
            .header("cache-control", "no-store")
            .header("x-frame-options", "DENY"),
        Err(_) => server_error(),
    }
}

/// A rendered page. Rendering our own templates only fails on a bug.
fn html<T: Template>(page: &T) -> Response {
    match page.render() {
        Ok(body) => Response::empty(200)
            .header("content-type", "text/html; charset=utf-8")
            .header("x-content-type-options", "nosniff")
            .header("referrer-policy", "strict-origin-when-cross-origin")
            .with_body(body.into_bytes()),
        Err(_) => server_error(),
    }
}

fn server_error() -> Response {
    text(500, "Something went wrong. Please try again.\n").header("cache-control", "no-store")
}

fn text(status: u16, body: &str) -> Response {
    Response::empty(status)
        .header("content-type", "text/plain; charset=utf-8")
        .with_body(body.as_bytes().to_vec())
}

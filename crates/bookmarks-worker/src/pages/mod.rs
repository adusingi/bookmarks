//! The HTML pages (ticket 03): askama templates rendered by the Worker, with
//! the old app's markup and class names. The CSS, fonts and the small
//! browser script come from `web/` (Vite) and are served by Workers Static
//! Assets, not by this code.
//!
//! - `/`: the public board ([`board`]).
//! - `/admin`: the owner's admin ([`admin`]), behind the page-owner check.
//! - `/capture`: the bookmarklet and the iOS Shortcut setup ([`capture`],
//!   ticket 04).
//! - `/save`: the bookmarklet's save window ([`save`], ticket 04); the
//!   only page that takes a form `POST`.
//! - `/agents`: "Use with your AI" ([`agents`], ticket 09), public.

pub mod admin;
pub mod agents;
pub mod board;
pub mod capture;
pub mod format;
pub mod save;
mod save_form;
pub mod theme;

use askama::Template;

use crate::auth;
use crate::host::Host;
use crate::http::{Request, Response};

/// Answer `req` when it is a page; `None` for every other path.
pub async fn handle(host: &dyn Host, req: &Request) -> Option<Response> {
    let path = req.url.path();
    if !matches!(
        path,
        "/" | "/admin" | "/capture" | save::PATH | agents::PATH
    ) {
        return None;
    }
    if path == save::PATH {
        return Some(save::handle(host, req).await);
    }
    if !matches!(req.method.as_str(), "GET" | "HEAD") {
        return Some(
            text(405, "Method not allowed\n")
                .header("allow", "GET, HEAD")
                .header("cache-control", "no-store"),
        );
    }
    Some(match path {
        "/" => board_page(host, req).await,
        "/capture" => capture_page(host, req).await,
        agents::PATH => {
            let origin = req.url.origin().ascii_serialization();
            html(&agents::page(&origin)).header("cache-control", "public, max-age=300")
        }
        _ => admin_page(host, req).await,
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

async fn capture_page(host: &dyn Host, req: &Request) -> Response {
    if auth::page_owner(host, req).await.is_none() {
        return auth::login_redirect(req);
    }
    let page = capture::page(&req.url.origin().ascii_serialization());
    private(html(&page))
}

/// Headers of an owner-only page: never cached, never framed, and no
/// `Referer` to other sites (the `/save` query holds the URL being saved).
/// `same-origin`, not `no-referrer`: with `no-referrer` browsers send
/// `Origin: null` on the page's own form `POST`, which `/save` refuses.
pub(crate) fn private(mut res: Response) -> Response {
    res.headers.retain(|(k, _)| *k != "referrer-policy");
    res.header("cache-control", "no-store")
        .header("x-frame-options", "DENY")
        .header("content-security-policy", "frame-ancestors 'none'")
        .header("referrer-policy", "same-origin")
}

/// A rendered page. Rendering our own templates only fails on a bug.
pub(crate) fn html<T: Template>(page: &T) -> Response {
    match page.render() {
        Ok(body) => Response::empty(200)
            .header("content-type", "text/html; charset=utf-8")
            .header("x-content-type-options", "nosniff")
            .header("referrer-policy", "strict-origin-when-cross-origin")
            .with_body(body.into_bytes()),
        Err(_) => server_error(),
    }
}

pub(crate) fn server_error() -> Response {
    text(500, "Something went wrong. Please try again.\n").header("cache-control", "no-store")
}

pub(crate) fn text(status: u16, body: &str) -> Response {
    Response::empty(status)
        .header("content-type", "text/plain; charset=utf-8")
        .with_body(body.as_bytes().to_vec())
}

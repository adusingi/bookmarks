//! `/save` (ticket 04, map D8): the bookmarklet's small window.
//!
//! - `GET /save?url=&title=&description=` shows the prefilled form and the
//!   AI-suggested category. A URL that is already saved shows its stored
//!   values and "already saved" (the button then updates it). A `GET` never
//!   writes: it only reads D1 and may ask the AI provider for a category.
//! - `POST /save` saves through the same `save_bookmark` tool as
//!   `/api/v1` (upsert by URL). It needs the owner's session, the session's
//!   CSRF token in the hidden field `csrf_token`, and a same-origin
//!   `Sec-Fetch-Site`/`Origin` ([`save_form::same_origin`]). The answer
//!   says what was saved; `web/src/capture.ts` then closes the window.
//!
//! The form works without JavaScript. Both answers are `no-store`, never
//! framed (no clickjacking of the button) and send no `Referer`.

use askama::Template;
use bookmarks_core::limits::{MAX_DESCRIPTION_LEN, MAX_TITLE_LEN};
use bookmarks_core::{Bookmark, Category, NewBookmark, validate_url};
use bookmarks_tools::{Backend, ToolError};

use super::save_form::{field, non_empty, prefill, same_origin};
use super::{format, html, private, server_error, text};
use crate::auth::{self, OwnerSession};
use crate::backend::HostBackend;
use crate::enrich;
use crate::host::{Host, HostError};
use crate::http::{Request, Response};
use crate::store::{bookmarks, categories};

/// The page path.
pub const PATH: &str = "/save";

/// A URL that is already saved.
pub struct Existing {
    /// The day it was saved, `YYYY-MM-DD` (UTC).
    pub date: String,
    /// Its category's name.
    pub category: String,
}

/// What a successful save stored.
pub struct Saved {
    /// True for a new bookmark, false for an update.
    pub created: bool,
    /// The stored title.
    pub title: String,
    /// The stored category's name.
    pub category: String,
    /// The URL.
    pub url: String,
    /// The URL without its scheme, cut for display.
    pub short_url: String,
}

/// The save window.
#[derive(Template)]
#[template(path = "save.html")]
pub struct SavePage {
    /// The session's CSRF token (hidden field `csrf_token`).
    pub csrf_token: String,
    /// The URL field.
    pub url: String,
    /// The title field (empty: read from the page on save).
    pub title: String,
    /// The description field.
    pub description: String,
    /// Every category, by name.
    pub categories: Vec<Category>,
    /// The selected category slug; empty means "pick for me" on save.
    pub selected: String,
    /// A line under the category: the AI suggestion or why there is none.
    pub hint: Option<String>,
    /// Set when the URL is already saved.
    pub existing: Option<Existing>,
    /// A failure message.
    pub error: Option<String>,
    /// Set after a successful save.
    pub saved: Option<Saved>,
}

impl SavePage {
    fn new(csrf_token: String, categories: Vec<Category>) -> Self {
        Self {
            csrf_token,
            url: String::new(),
            title: String::new(),
            description: String::new(),
            categories,
            selected: String::new(),
            hint: None,
            existing: None,
            error: None,
            saved: None,
        }
    }

    /// Show the stored values of an already saved URL.
    fn show_existing(&mut self, b: Bookmark) {
        self.title = b.title;
        self.description = b.description.unwrap_or_default();
        self.selected = b.category.slug;
        self.existing = Some(Existing {
            date: b.created_at.get(..10).unwrap_or_default().to_owned(),
            category: b.category.name,
        });
    }

    fn respond(&self, status: u16) -> Response {
        let mut res = html(self);
        if res.status == 200 {
            res.status = status;
        }
        res
    }
}

/// Answer `GET`, `HEAD` and `POST /save`.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let post = match req.method.as_str() {
        "GET" | "HEAD" => false,
        "POST" => true,
        _ => {
            return text(405, "Method not allowed\n")
                .header("allow", "GET, HEAD, POST")
                .header("cache-control", "no-store");
        }
    };
    // The browser's own word first: a cross-site form never gets further.
    if post && !same_origin(req) {
        return private(text(403, "Cross-site request refused.\n"));
    }
    let Some(session) = auth::page_owner(host, req).await else {
        return auth::login_redirect(req);
    };
    let res = if post {
        save(host, req, &session).await
    } else {
        show(host, req, session.csrf_token()).await
    };
    private(res.unwrap_or_else(|_| server_error()))
}

/// The form, prefilled from the query. Reads only.
async fn show(host: &dyn Host, req: &Request, csrf: String) -> Result<Response, HostError> {
    let mut page = SavePage::new(csrf, categories::list(host).await?);
    page.url = prefill(req.query("url"), usize::MAX);
    page.title = prefill(req.query("title"), MAX_TITLE_LEN);
    page.description = prefill(req.query("description"), MAX_DESCRIPTION_LEN);
    if page.url.is_empty() {
        return Ok(page.respond(200));
    }
    if let Err(e) = validate_url("url", &page.url) {
        page.error = Some(ToolError::from(e).message);
        return Ok(page.respond(200));
    }
    if let Some(b) = bookmarks::by_url(host, &page.url).await? {
        page.show_existing(b);
        return Ok(page.respond(200));
    }
    if page.title.is_empty() {
        page.hint = Some("The title and the category come from the page when you save.".into());
        return Ok(page.respond(200));
    }
    let slugs: Vec<String> = page.categories.iter().map(|c| c.slug.clone()).collect();
    let description = non_empty(&page.description);
    let pick =
        enrich::pick_category(host, &page.url, &page.title, description.as_deref(), &slugs).await;
    if pick.source == "ai" {
        page.selected = pick.slug;
        page.hint = Some("Suggested by AI. Change it if it is wrong.".into());
    } else {
        page.hint = pick.note.map(|n| n.replace('`', ""));
    }
    Ok(page.respond(200))
}

/// Save the form (insert, or update the URL's bookmark).
async fn save(
    host: &dyn Host,
    req: &Request,
    session: &OwnerSession,
) -> Result<Response, HostError> {
    let mut page = SavePage::new(session.csrf_token(), categories::list(host).await?);
    let get = |name: &str| field(req, name).unwrap_or_default();
    page.url = js_trimmed(&get("url"));
    page.title = get("title");
    page.description = get("description");
    page.selected = get("category");
    if !session.verify_csrf(&get("csrf_token")) {
        page.error = Some("The form expired. Reload the page and try again.".into());
        return Ok(page.respond(403));
    }
    let input = NewBookmark {
        url: page.url.clone(),
        title: non_empty(&page.title),
        description: non_empty(&page.description),
        category_slug: non_empty(&page.selected),
    };
    match (HostBackend { host }).save_bookmark(input).await {
        Ok(result) => {
            let b = result.bookmark;
            page.saved = Some(Saved {
                created: result.created,
                short_url: format::short_url(&b.url),
                title: b.title,
                category: b.category.name,
                url: b.url,
            });
            Ok(page.respond(200))
        }
        Err(e) => {
            if let Ok(Some(b)) = bookmarks::by_url(host, &page.url).await {
                page.existing = Some(Existing {
                    date: b.created_at.get(..10).unwrap_or_default().to_owned(),
                    category: b.category.name,
                });
            }
            page.error = Some(e.message);
            Ok(page.respond(e.kind.status()))
        }
    }
}

fn js_trimmed(value: &str) -> String {
    bookmarks_core::js::js_trim(value).to_owned()
}

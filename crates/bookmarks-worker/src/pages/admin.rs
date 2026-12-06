//! `GET /admin`: edit and delete links, create and rename categories. The
//! same data as the old `app/admin/page.tsx` (the newest 200 links and every
//! category by name). Only the owner sees it; anyone else is sent to
//! `/login?next=/admin` (ticket 05 owns the login).

use askama::Template;
use bookmarks_core::Category;

use super::format;
use crate::host::{Host, HostError};
use crate::store::bookmarks::{self, Filter};
use crate::store::categories;

/// How many links the admin lists (as before).
const LIMIT: u32 = 200;

/// One row of the links table.
pub struct AdminLink {
    /// Database id.
    pub id: i64,
    /// The URL.
    pub url: String,
    /// The URL without its scheme, cut to 32 UTF-16 units.
    pub short_url: String,
    /// The title.
    pub title: String,
    /// The category slug (the selected option).
    pub category_slug: String,
}

/// The admin page.
#[derive(Template)]
#[template(path = "admin.html")]
pub struct AdminPage {
    /// The session's CSRF token (`<meta name="csrf-token">`).
    pub csrf_token: String,
    /// Every category, by name.
    pub categories: Vec<Category>,
    /// The newest links.
    pub links: Vec<AdminLink>,
}

/// Build the admin page for a signed-in owner.
///
/// # Errors
/// [`HostError::Storage`] when the database fails.
pub async fn page(host: &dyn Host, csrf_token: String) -> Result<AdminPage, HostError> {
    let items = bookmarks::list(host, &Filter::default(), LIMIT, 0).await?;
    let categories = categories::list(host).await?;
    let links = items
        .into_iter()
        .map(|b| AdminLink {
            id: b.id,
            short_url: format::short_url(&b.url),
            url: b.url,
            title: b.title,
            category_slug: b.category.slug,
        })
        .collect();
    Ok(AdminPage {
        csrf_token,
        categories,
        links,
    })
}

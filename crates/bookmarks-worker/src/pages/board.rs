//! `GET /`: the public board. The same data and rules as the old
//! `app/page.tsx` + `ResourceList`: the newest 200 links, the categories
//! that have links among them (by name), the first four filters and
//! "+N more" when there are more than five.
//!
//! The page works without JavaScript: the filters are submit buttons of a
//! GET form (`?category=<slug>`, `?more=1`), and the server renders that
//! state. With JavaScript, `web/src/board.ts` filters in place: every link
//! and filter is in the page, and the ones not shown carry `hidden`.

use askama::Template;
use bookmarks_core::{Bookmark, Category};

use super::{format, theme};
use crate::host::{Host, HostError};
use crate::http::Request;
use crate::store::bookmarks::{self, Filter};
use crate::store::categories;

/// How many links the board shows (as before).
const LIMIT: u32 = 200;
/// More populated categories than this collapse behind "+N more".
const MAX_VISIBLE: usize = 5;

const DEFAULT_TITLE: &str = "Curated Links";
const DEFAULT_SUMMARY: &str = "Collected by you — newest first";

/// One filter button.
pub struct FilterView {
    /// Category slug.
    pub slug: String,
    /// Category name.
    pub name: String,
    /// Links in this category among the shown ones.
    pub count: usize,
    /// The current filter.
    pub active: bool,
    /// Behind "+N more".
    pub hidden: bool,
}

/// One link.
pub struct LinkView {
    /// The URL.
    pub url: String,
    /// The title.
    pub title: String,
    /// Category name.
    pub category: String,
    /// Category slug (the filter key).
    pub slug: String,
    /// Stored creation time (`datetime` of the date).
    pub created_at: String,
    /// "05 Dec", in UTC.
    pub date: String,
    /// Not in the current filter.
    pub hidden: bool,
}

/// The board page.
#[derive(Template)]
#[template(path = "board.html")]
pub struct BoardPage {
    /// `BOARD_TITLE`.
    pub board_title: String,
    /// `BOARD_SUMMARY`.
    pub summary: String,
    /// `WEATHER_LAT` and `WEATHER_LON` are set: the badge is not a button.
    pub fixed_weather: bool,
    /// Every link (up to 200).
    pub links: Vec<LinkView>,
    /// Every populated category.
    pub filters: Vec<FilterView>,
    /// The active category slug, if any.
    pub active: Option<String>,
    /// The mobile toggle label.
    pub active_label: String,
    /// "+N more" is shown with this N (0: no button).
    pub more_count: usize,
    /// The theme button's label before the script runs.
    pub theme_label: &'static str,
}

impl BoardPage {
    /// The value a filter button submits: clicking the active one clears it.
    #[must_use]
    pub fn submit_value(&self, filter: &FilterView) -> String {
        if filter.active {
            String::new()
        } else {
            filter.slug.clone()
        }
    }

    /// True when the filters behind "+N more" are shown.
    #[must_use]
    pub fn expanded(&self) -> bool {
        self.more_count == 0 && self.filters.len() > MAX_VISIBLE
    }
}

/// Build the board for `req` (`?category=`, `?more=1`).
///
/// # Errors
/// [`HostError::Storage`] when the database fails.
pub async fn page(host: &dyn Host, req: &Request) -> Result<BoardPage, HostError> {
    let items = bookmarks::list(host, &Filter::default(), LIMIT, 0).await?;
    let cats = categories::list(host).await?;
    let wanted = req.query("category").filter(|c| !c.is_empty());
    let more = req.query("more").is_some_and(|m| m == "1");
    Ok(build(host, &items, &cats, wanted.as_deref(), more))
}

fn build(
    host: &dyn Host,
    items: &[Bookmark],
    cats: &[Category],
    wanted: Option<&str>,
    more: bool,
) -> BoardPage {
    let count = |slug: &str| items.iter().filter(|b| b.category.slug == slug).count();
    let populated: Vec<(&Category, usize)> = cats
        .iter()
        .map(|c| (c, count(&c.slug)))
        .filter(|(_, n)| *n > 0)
        .collect();
    // An unknown or empty category shows every link.
    let active = wanted.and_then(|w| populated.iter().find(|(c, _)| c.slug == w));
    let active_index = active.and_then(|(a, _)| populated.iter().position(|(c, _)| c.id == a.id));
    let has_more = populated.len() > MAX_VISIBLE;
    // An active filter behind "+N more" expands the list, so it is visible.
    let expanded = more || active_index.is_some_and(|i| i >= MAX_VISIBLE - 1);
    let collapsed = has_more && !expanded;
    let filters = populated
        .iter()
        .enumerate()
        .map(|(i, (c, n))| FilterView {
            slug: c.slug.clone(),
            name: c.name.clone(),
            count: *n,
            active: active_index == Some(i),
            hidden: collapsed && i >= MAX_VISIBLE - 1,
        })
        .collect();
    let active_slug = active.map(|(c, _)| c.slug.clone());
    let links = items
        .iter()
        .map(|b| LinkView {
            url: b.url.clone(),
            title: b.title.clone(),
            category: b.category.name.clone(),
            slug: b.category.slug.clone(),
            created_at: b.created_at.clone(),
            date: format::short_date(&b.created_at),
            hidden: active_slug.as_ref().is_some_and(|a| *a != b.category.slug),
        })
        .collect();
    let var = |name: &str, default: &str| host.var(name).unwrap_or_else(|| default.to_owned());
    BoardPage {
        board_title: var("BOARD_TITLE", DEFAULT_TITLE),
        summary: var("BOARD_SUMMARY", DEFAULT_SUMMARY),
        fixed_weather: host.var("WEATHER_LAT").is_some() && host.var("WEATHER_LON").is_some(),
        links,
        filters,
        active_label: active.map_or_else(|| "All links".to_owned(), |(c, _)| c.name.clone()),
        active: active_slug,
        more_count: if collapsed {
            populated.len() - (MAX_VISIBLE - 1)
        } else {
            0
        },
        theme_label: theme::DEFAULT_LABEL,
    }
}

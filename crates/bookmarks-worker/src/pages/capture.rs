//! `GET /capture` (ticket 04, map D8): how the owner saves links while
//! reading. A desktop bookmarklet that opens `/save` in a small window, and
//! the step-by-step build of an iOS share-sheet Shortcut that posts to
//! `/api/v1/bookmarks` with a personal access token.

use askama::Template;
use bookmarks_core::limits::{MAX_DESCRIPTION_LEN, MAX_TITLE_LEN};

/// The ready-made iOS Shortcut, shared from an iPhone as an iCloud link.
///
/// OWNER: only you can make this link. Build the Shortcut on an iPhone with
/// the steps on `/capture`, then Share → "Copy iCloud Link", and put the
/// `https://www.icloud.com/shortcuts/…` URL here. The page then shows an
/// "Add the Shortcut" button above the steps. Until then it says that the
/// link is not published yet.
pub const ICLOUD_SHORTCUT_URL: Option<&str> = None;

/// Name of the save window: a second click reuses the open window.
pub const WINDOW_NAME: &str = "bookmarks-save";

/// Size of the save window, in CSS pixels.
pub const WINDOW_FEATURES: &str = "width=560,height=720";

/// The bookmarklet's script for the site at `origin`.
///
/// It reads the page's own URL, title and meta description (or
/// `og:description`), collapses white space, cuts title and description to
/// the core limits in UTF-16 units (a cut surrogate pair is dropped, so
/// `encodeURIComponent` cannot throw), and opens
/// `<origin>/save?url=&title=&description=` in a small window. It adds no
/// element and loads no script into the page, so a strict
/// `Content-Security-Policy` on the page does not stop it. The URL is not
/// cut: a cut URL is a wrong URL, and `/save` explains a too-long one.
/// The script has no `%` (a `javascript:` URL is percent-decoded first),
/// and its body is a block, so it returns `undefined` and the page stays.
#[must_use]
pub fn bookmarklet_source(origin: &str) -> String {
    format!(
        "(()=>{{const d=document,e=encodeURIComponent,\
m=d.querySelector('meta[name=description i],meta[property=\"og:description\"]'),\
c=(s,n)=>(s||'').replace(/\\s+/g,' ').trim().slice(0,n).replace(/[\\uD800-\\uDBFF]$/,'');\
window.open('{origin}/save?url='+e(location.href)+'&title='+e(c(d.title,{MAX_TITLE_LEN}))\
+'&description='+e(c(m&&m.content,{MAX_DESCRIPTION_LEN})),'{WINDOW_NAME}','{WINDOW_FEATURES}')}})()"
    )
}

/// The `javascript:` link the owner drags to the bookmarks bar.
#[must_use]
pub fn bookmarklet(origin: &str) -> String {
    format!("javascript:{}", bookmarklet_source(origin))
}

/// The capture page.
#[derive(Template)]
#[template(path = "capture.html")]
pub struct CapturePage {
    /// This site's origin, for the Shortcut steps and the curl test.
    pub origin: String,
    /// The bookmarklet's `javascript:` URL.
    pub bookmarklet: String,
    /// The iCloud link of the ready-made Shortcut, once the owner made it.
    pub icloud_link: Option<&'static str>,
}

/// The capture page for the site at `origin` (`https://host[:port]`).
#[must_use]
pub fn page(origin: &str) -> CapturePage {
    CapturePage {
        origin: origin.to_owned(),
        bookmarklet: bookmarklet(origin),
        icloud_link: ICLOUD_SHORTCUT_URL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarklet_is_a_safe_javascript_url() {
        let link = bookmarklet("https://bookmarks.test");
        assert!(link.starts_with("javascript:(()=>{"));
        assert!(link.ends_with("})()"));
        assert!(link.contains("window.open('https://bookmarks.test/save?url='"));
        assert!(link.contains("c(d.title,500)"));
        assert!(link.contains("c(m&&m.content,1000)"));
        assert!(link.contains("'bookmarks-save','width=560,height=720')"));
        // Percent signs would be decoded before the script runs.
        assert!(!link.contains('%'));
        // Nothing is added to the page.
        assert!(!link.contains("createElement"));
        assert!(!link.contains("appendChild"));
    }
}

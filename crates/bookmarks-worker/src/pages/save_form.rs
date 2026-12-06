//! The plain parts of `/save`: form fields, the same-origin check of the
//! `POST`, and the cut of prefilled values.

use bookmarks_core::js::{collapse_js_space, js_trim, utf16_prefix};
use url::form_urlencoded;

use crate::http::Request;

/// The decoded form field `name` of a `POST` body.
pub(super) fn field(req: &Request, name: &str) -> Option<String> {
    form_urlencoded::parse(&req.body)
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// The trimmed field, or `None` when it is empty.
pub(super) fn non_empty(value: &str) -> Option<String> {
    let value = js_trim(value);
    (!value.is_empty()).then(|| value.to_owned())
}

/// A prefilled text value: white space collapsed, trimmed and cut to
/// `max` UTF-16 code units (the core limits), as the bookmarklet does.
pub(super) fn prefill(value: Option<String>, max: usize) -> String {
    let value = collapse_js_space(&value.unwrap_or_default());
    utf16_prefix(js_trim(&value), max).to_owned()
}

/// A second check of the save `POST`, on top of the CSRF token: the
/// browser's own word that the form comes from this site.
///
/// - `Sec-Fetch-Site`, when sent, must be `same-origin` (`same-site`,
///   `cross-site` and `none` are refused).
/// - `Origin`, when sent, must be this site's origin (`null` is refused).
///
/// A request with neither header (an old browser, a script) passes here;
/// the session's CSRF token, which only this site's pages carry, still
/// decides.
pub(super) fn same_origin(req: &Request) -> bool {
    let own = req.url.origin().ascii_serialization();
    let site_ok = req
        .header("sec-fetch-site")
        .is_none_or(|site| site.trim().eq_ignore_ascii_case("same-origin"));
    let origin_ok = req.header("origin").is_none_or(|o| o.trim() == own);
    site_ok && origin_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(headers: &[(&str, &str)]) -> Request {
        let url = "https://bookmarks.test/save".parse().unwrap();
        headers
            .iter()
            .fold(Request::new("POST", url), |r, (k, v)| r.with_header(k, v))
    }

    #[test]
    fn same_origin_needs_both_signals_to_agree() {
        assert!(same_origin(&post(&[])));
        assert!(same_origin(&post(&[("sec-fetch-site", "same-origin")])));
        assert!(same_origin(&post(&[
            ("sec-fetch-site", "same-origin"),
            ("origin", "https://bookmarks.test"),
        ])));
        for bad in [
            vec![("sec-fetch-site", "cross-site")],
            vec![("sec-fetch-site", "same-site")],
            vec![("sec-fetch-site", "none")],
            vec![("origin", "https://evil.test")],
            vec![("origin", "null")],
            vec![
                ("sec-fetch-site", "same-origin"),
                ("origin", "http://bookmarks.test"),
            ],
        ] {
            assert!(!same_origin(&post(&bad)), "{bad:?}");
        }
    }

    #[test]
    fn prefill_collapses_trims_and_cuts() {
        assert_eq!(prefill(Some("  a \n\t b  ".into()), 10), "a b");
        assert_eq!(prefill(Some("abcdef".into()), 3), "abc");
        // A cut surrogate pair is dropped, not split.
        assert_eq!(prefill(Some("ab😀".into()), 3), "ab");
        assert_eq!(prefill(None, 3), "");
        assert_eq!(non_empty("  "), None);
        assert_eq!(non_empty(" x "), Some("x".into()));
    }
}

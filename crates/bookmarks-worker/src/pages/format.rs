//! Small text formats of the pages, the same as the old React components.

/// `en-GB` short month names, as ICU writes them (September is "Sept").
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

/// "05 Dec": `toLocaleDateString("en-GB", { day: "2-digit", month: "short" })`
/// in UTC. The browser script rewrites it in the reader's time zone; this
/// is what a reader without JavaScript sees. `created_at` is the stored
/// `YYYY-MM-DDTHH:MM:SS…Z` text; anything else gives an empty string.
#[must_use]
pub fn short_date(created_at: &str) -> String {
    let month = created_at
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| m.checked_sub(1))
        .and_then(|m| MONTHS.get(m));
    let day = created_at
        .get(8..10)
        .filter(|d| d.bytes().all(|b| b.is_ascii_digit()));
    match (day, month) {
        (Some(day), Some(month)) => format!("{day} {month}"),
        _ => String::new(),
    }
}

/// The admin's URL column: `url.replace(/^https?:\/\//, "").slice(0, 32)`.
/// `slice` counts UTF-16 code units; a cut surrogate pair shows as U+FFFD,
/// as the browser showed the lone surrogate.
#[must_use]
pub fn short_url(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let mut out = String::new();
    let mut units = 0;
    for c in rest.chars() {
        let len = c.len_utf16();
        if units + len > 32 {
            if units < 32 {
                out.push('\u{FFFD}');
            }
            break;
        }
        units += len;
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_match_en_gb() {
        assert_eq!(short_date("2026-12-05T03:10:00.000000Z"), "05 Dec");
        assert_eq!(short_date("2026-09-14T12:00:00.000000Z"), "14 Sept");
        assert_eq!(short_date("garbage"), "");
        assert_eq!(short_date("2026-13-01T00:00:00Z"), "");
    }

    #[test]
    fn urls_are_cut_like_js() {
        assert_eq!(short_url("https://example.com/a"), "example.com/a");
        assert_eq!(short_url("HTTP://x.y"), "HTTP://x.y");
        assert_eq!(
            short_url("mailto:someone@example.com"),
            "mailto:someone@example.com"
        );
        let long = format!("http://{}", "a".repeat(40));
        assert_eq!(short_url(&long), "a".repeat(32));
        let emoji = format!("https://{}🚀z", "a".repeat(31));
        assert_eq!(short_url(&emoji), format!("{}\u{FFFD}", "a".repeat(31)));
    }
}

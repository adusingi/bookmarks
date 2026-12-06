//! `String#localeCompare` (ICU root collation) for the country list, close
//! enough for names: accents and case are second- and third-level
//! differences, spaces and punctuation sort before digits and letters
//! (non-ignorable), in ICU's punctuation order. Checked against Node's
//! output in `fixtures/legacy-api.json`.

use std::cmp::Ordering;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// ICU root order of common punctuation and symbols (all before digits).
const PUNCTUATION: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

/// The collation elements of one string: (primary, secondary, tertiary).
fn elements(s: &str) -> Vec<(u32, u32, u8)> {
    let mut out: Vec<(u32, u32, u8)> = Vec::new();
    for c in s.nfd() {
        if is_combining_mark(c) {
            if let Some(last) = out.last_mut() {
                last.1 = last.1.saturating_mul(31).saturating_add(u32::from(c));
            }
            continue;
        }
        let lower = c.to_lowercase().next().unwrap_or(c);
        let primary = if c.is_whitespace() {
            1
        } else if let Some(i) = PUNCTUATION.find(c) {
            u32::try_from(i).map_or(0x100, |i| 0x10 + i)
        } else if c.is_ascii_digit() {
            0x1000 + u32::from(c)
        } else if c.is_alphanumeric() {
            0x10_000 + u32::from(lower)
        } else {
            0x200 + u32::from(c) % 0xD00
        };
        let tertiary = u8::from(c != lower);
        out.push((primary, 0, tertiary));
    }
    out
}

/// Compare like `a.localeCompare(b)` with the default (root) locale.
#[must_use]
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let (ea, eb) = (elements(a), elements(b));
    let level = |f: fn(&(u32, u32, u8)) -> u32| {
        let x: Vec<u32> = ea.iter().map(f).collect();
        let y: Vec<u32> = eb.iter().map(f).collect();
        x.cmp(&y)
    };
    level(|e| e.0)
        .then_with(|| level(|e| e.1))
        .then_with(|| level(|e| u32::from(e.2)))
        .then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_node_on_tricky_names() {
        // Node 26: [...].sort((a, b) => a.localeCompare(b))
        let want = [
            "Åland Islands",
            "Côte d'Ivoire",
            "Cote X",
            "Cuba",
            "Curaçao",
            "Guinea",
            "Guinea-Bissau",
            "Saint Barthélemy",
            "Saint Helena",
            "Saint-Martin",
            "St. Lucia",
            "United Kingdom",
            "United States",
            "Zambia",
        ];
        let mut got = want;
        got.reverse();
        got.sort_by(|a, b| locale_compare(a, b));
        assert_eq!(got, want);
    }
}

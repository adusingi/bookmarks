//! Small helpers that reproduce JavaScript string semantics exactly.
//!
//! The TypeScript code counts and cuts strings in UTF-16 code units
//! (`.length`, `.slice`) and trims with the ECMAScript white-space set. These
//! helpers give the same results on Rust `&str`, so limits, cuts and trims
//! match the old code byte for byte.

use std::fmt::Write as _;

/// `s.length` in JavaScript: the number of UTF-16 code units.
#[must_use]
pub fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `s.slice(0, end)` in JavaScript, as Node writes it as UTF-8.
///
/// When `end` falls inside a surrogate pair, JavaScript keeps a lone high
/// surrogate, and Node writes it as U+FFFD. This function does the same, so
/// the output bytes match.
#[must_use]
pub fn utf16_prefix(s: &str, end: usize) -> String {
    let (mut out, dangling) = utf16_cut(s, end);
    if dangling.is_some() {
        out.push(char::REPLACEMENT_CHARACTER);
    }
    out
}

/// `s.slice(0, end)` in JavaScript as whole characters, plus the lone high
/// surrogate JavaScript would keep when `end` splits a surrogate pair.
#[must_use]
pub fn utf16_cut(s: &str, end: usize) -> (String, Option<u16>) {
    let mut out = String::with_capacity(s.len().min(end * 3));
    let mut units = 0;
    for c in s.chars() {
        let n = c.len_utf16();
        if units + n > end {
            if units < end {
                let mut pair = [0u16; 2];
                return (out, Some(c.encode_utf16(&mut pair)[0]));
            }
            break;
        }
        out.push(c);
        units += n;
    }
    (out, None)
}

/// ECMAScript `WhiteSpace` + `LineTerminator`: the set that `\s`, `trim()`
/// and `trimEnd()` use. It differs from [`char::is_whitespace`]: it has
/// U+FEFF and does not have U+0085.
#[must_use]
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `s.trim()` in JavaScript.
#[must_use]
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `s.trimEnd()` in JavaScript.
#[must_use]
pub fn js_trim_end(s: &str) -> &str {
    s.trim_end_matches(is_js_space)
}

/// `s.replace(/\s+/g, " ")` in JavaScript.
#[must_use]
pub fn collapse_js_space(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = false;
    for c in s.chars() {
        if is_js_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// `JSON.stringify(s)` in JavaScript for a string: a double-quoted string with
/// `"`, `\` and C0 controls escaped, everything else (non-ASCII, DEL,
/// U+2028/U+2029) kept as is. This is also a valid YAML double-quoted scalar.
#[must_use]
pub fn json_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_counts_surrogate_pairs() {
        assert_eq!(utf16_len("a🚀"), 3);
        assert_eq!(utf16_prefix("a🚀b", 2), "a\u{FFFD}");
        assert_eq!(utf16_prefix("a🚀b", 3), "a🚀");
        assert_eq!(utf16_prefix("ab", 10), "ab");
    }

    #[test]
    fn js_space_set() {
        assert!(is_js_space('\u{FEFF}'));
        assert!(!is_js_space('\u{85}'));
        assert_eq!(js_trim("\u{A0} x \u{3000}"), "x");
        assert_eq!(collapse_js_space("a \n\t b"), "a b");
    }

    #[test]
    fn json_quote_matches_json_stringify() {
        assert_eq!(
            json_quote("a\"b\\c\u{1}\u{7f}é"),
            "\"a\\\"b\\\\c\\u0001\u{7f}é\""
        );
    }
}

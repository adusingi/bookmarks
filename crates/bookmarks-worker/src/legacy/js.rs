//! JavaScript number and URL semantics the old Next.js routes relied on, so
//! the legacy JSON stays byte-identical (decision D6).

use serde::{Serialize, Serializer};

/// A number written the way `JSON.stringify` writes it: integral values
/// without a fraction (`35`, not `35.0`), `-0` as `0`, non-finite as `null`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JsNumber(pub f64);

impl Serialize for JsNumber {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let v = self.0;
        if !v.is_finite() {
            return s.serialize_none();
        }
        #[allow(clippy::cast_possible_truncation, clippy::float_cmp)]
        if v.fract() == 0.0 && v.abs() < 9.007_199_254_740_992e15 {
            return s.serialize_i64(v as i64);
        }
        s.serialize_f64(v)
    }
}

/// `Math.round(x)`: half-way cases round toward +∞ (`-2.5` → `-2`).
#[must_use]
pub fn round(x: f64) -> f64 {
    if !x.is_finite() || x.fract() == 0.0 {
        return x;
    }
    (x + 0.5).floor()
}

/// `Number(text)` for the forms a query string can hold: empty or blank is
/// `0`, decimal and exponent literals, `0x`/`0o`/`0b` integers and
/// `Infinity`; anything else is NaN.
#[must_use]
pub fn number(text: &str) -> f64 {
    let t = bookmarks_core::js::js_trim(text);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = t.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    if unsigned == "Infinity" {
        return if t.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let literal = unsigned
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
        && unsigned
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_digit() || b == b'.');
    if !literal {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

/// `encodeURIComponent`: escape every byte except `A-Z a-z 0-9 - _ . ! ~ * ' ( )`.
#[must_use]
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(v: f64) -> String {
        serde_json::to_string(&JsNumber(v)).unwrap_or_default()
    }

    #[test]
    fn numbers_print_like_json_stringify() {
        assert_eq!(json(35.0), "35");
        assert_eq!(json(-0.0), "0");
        assert_eq!(json(35.6895), "35.6895");
        assert_eq!(json(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(json(f64::NAN), "null");
        assert_eq!(json(-12.5), "-12.5");
    }

    #[test]
    fn math_round_and_number() {
        assert_eq!(round(12.5), 13.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(json(round(-0.4)), "0");
        assert_eq!(number(""), 0.0);
        assert_eq!(number(" 10 "), 10.0);
        assert_eq!(number("1e2"), 100.0);
        assert_eq!(number("0x10"), 16.0);
        assert_eq!(number("-Infinity"), f64::NEG_INFINITY);
        assert!(number("ten").is_nan());
        assert!(number("inf").is_nan());
        assert!(number("1,5").is_nan());
    }

    #[test]
    fn uri_component() {
        assert_eq!(
            encode_uri_component("São Paulo/x?&"),
            "S%C3%A3o%20Paulo%2Fx%3F%26"
        );
        assert_eq!(
            encode_uri_component("a-b_c.d!e~f*g'h(i)"),
            "a-b_c.d!e~f*g'h(i)"
        );
        assert_eq!(encode_uri_component("東京"), "%E6%9D%B1%E4%BA%AC");
    }
}

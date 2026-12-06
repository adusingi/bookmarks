//! Creation times as stored text (decision D6).
//!
//! D1 stores `created_at` as text in one canonical form:
//! `YYYY-MM-DDTHH:MM:SS.ffffffZ` — UTC, always six fraction digits. It keeps
//! every Postgres `timestamptz` exactly (Postgres has microseconds), and the
//! fixed width makes text order equal time order, so `ORDER BY created_at`
//! is right in SQLite.
//!
//! The old API wrote times with JavaScript `Date#toISOString()`
//! (milliseconds, the rest cut off); [`to_js_iso`] gives that form.

use crate::Error;

/// Days from 1970-01-01 to the civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day number from 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A small cursor over ASCII text.
struct Cursor<'a> {
    rest: &'a [u8],
}

impl Cursor<'_> {
    fn digits(&mut self, n: usize) -> Option<i64> {
        let (head, tail) = self.rest.split_at_checked(n)?;
        if !head.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.rest = tail;
        Some(head.iter().fold(0, |acc, b| acc * 10 + i64::from(b - b'0')))
    }

    fn eat(&mut self, options: &[u8]) -> Option<u8> {
        let (&first, tail) = self.rest.split_first()?;
        options.contains(&first).then(|| {
            self.rest = tail;
            first
        })
    }
}

/// Microseconds since 1970-01-01T00:00:00Z.
///
/// Accepts RFC 3339 (`2026-03-01T10:20:30.123456Z`, `…+09:00`) and the
/// Postgres text form (`2026-03-01 10:20:30.123456+00`, `+0530`, `+05:30:00`).
/// Fractions beyond microseconds must be zero.
///
/// # Errors
/// [`Error::InvalidTimestamp`] when the text is not such a time.
pub fn parse_micros(text: &str) -> Result<i64, Error> {
    parse(text.trim()).ok_or(Error::InvalidTimestamp)
}

fn parse(text: &str) -> Option<i64> {
    let mut c = Cursor {
        rest: text.as_bytes(),
    };
    let year = c.digits(4)?;
    c.eat(b"-")?;
    let month = c.digits(2)?;
    c.eat(b"-")?;
    let day = c.digits(2)?;
    c.eat(b"Tt ")?;
    let hour = c.digits(2)?;
    c.eat(b":")?;
    let minute = c.digits(2)?;
    c.eat(b":")?;
    let second = c.digits(2)?;
    let valid = (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !valid {
        return None;
    }
    let mut micros = 0;
    if c.eat(b".").is_some() {
        let mut n = 0;
        while let Some(d) = c.digits(1) {
            n += 1;
            if n <= 6 {
                micros = micros * 10 + d;
            } else if d != 0 || n > 9 {
                return None;
            }
        }
        if n == 0 {
            return None;
        }
        micros *= 10_i64.pow(6_u32.saturating_sub(n));
    }
    let offset_seconds = match c.eat(b"Zz+-")? {
        b'Z' | b'z' => 0,
        sign => {
            let h = c.digits(2)?;
            let colon = c.eat(b":").is_some();
            let m = c.digits(2).unwrap_or(0);
            let s = if colon && c.eat(b":").is_some() {
                c.digits(2)?
            } else {
                0
            };
            if h > 23 || m > 59 || s > 59 {
                return None;
            }
            let total = h * 3600 + m * 60 + s;
            if sign == b'-' { -total } else { total }
        }
    };
    if !c.rest.is_empty() {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second
        - offset_seconds;
    Some(seconds * 1_000_000 + micros)
}

fn civil_parts(micros: i64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let seconds = micros.div_euclid(1_000_000);
    let frac = micros.rem_euclid(1_000_000);
    let days = seconds.div_euclid(86_400);
    let tod = seconds.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (y, m, d, tod / 3600, tod % 3600 / 60, tod % 60, frac)
}

/// The canonical stored form of a time: `YYYY-MM-DDTHH:MM:SS.ffffffZ`.
#[must_use]
pub fn format_micros(micros: i64) -> String {
    let (y, m, d, h, min, s, frac) = civil_parts(micros);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{frac:06}Z")
}

/// Parse any accepted form and return the canonical stored form.
///
/// # Errors
/// [`Error::InvalidTimestamp`], see [`parse_micros`].
pub fn normalize_timestamp(text: &str) -> Result<String, Error> {
    parse_micros(text).map(format_micros)
}

/// The time as JavaScript `Date#toISOString()` wrote it in the old API:
/// milliseconds, extra digits cut off (not rounded), `Z`. Text that does not
/// parse is returned as is.
#[must_use]
pub fn to_js_iso(text: &str) -> String {
    match parse_micros(text) {
        Ok(micros) => {
            let (y, m, d, h, min, s, frac) = civil_parts(micros);
            format!(
                "{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{:03}Z",
                frac / 1000
            )
        }
        Err(_) => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postgres_and_rfc3339_forms() {
        let cases = [
            (
                "2026-03-01 10:20:30.123456+00",
                "2026-03-01T10:20:30.123456Z",
            ),
            ("2026-03-01 10:20:30+00", "2026-03-01T10:20:30.000000Z"),
            ("2026-03-01 10:20:30.12+09", "2026-03-01T01:20:30.120000Z"),
            ("2026-03-01T00:20:30.5-05:30", "2026-03-01T05:50:30.500000Z"),
            ("2024-02-29T23:59:59.999999Z", "2024-02-29T23:59:59.999999Z"),
            ("2026-01-01 00:00:00+01", "2025-12-31T23:00:00.000000Z"),
            (
                "2026-01-01 00:00:00+05:30:15",
                "2025-12-31T18:29:45.000000Z",
            ),
            ("1969-12-31T23:59:59.000001Z", "1969-12-31T23:59:59.000001Z"),
            (
                "2026-03-01T10:20:30.123456000Z",
                "2026-03-01T10:20:30.123456Z",
            ),
        ];
        for (input, want) in cases {
            assert_eq!(normalize_timestamp(input).as_deref(), Ok(want), "{input}");
        }
    }

    #[test]
    fn rejects_bad_times() {
        for bad in [
            "",
            "2026-02-29 00:00:00+00",
            "2026-13-01T00:00:00Z",
            "2026-03-01T24:00:00Z",
            "2026-03-01T10:20:30",
            "2026-03-01T10:20:30.Z",
            "2026-03-01T10:20:30.1234567Z",
            "2026-03-01T10:20:30Zx",
            "yesterday",
        ] {
            assert_eq!(
                normalize_timestamp(bad),
                Err(Error::InvalidTimestamp),
                "{bad}"
            );
        }
    }

    #[test]
    fn js_iso_truncates_to_milliseconds() {
        assert_eq!(
            to_js_iso("2026-03-01T10:20:30.123999Z"),
            "2026-03-01T10:20:30.123Z"
        );
        assert_eq!(
            to_js_iso("2026-03-01 10:20:30.1239+09"),
            "2026-03-01T01:20:30.123Z"
        );
        assert_eq!(to_js_iso("not a time"), "not a time");
    }

    #[test]
    fn canonical_text_sorts_like_time() {
        let a = normalize_timestamp("2026-03-01 10:20:30.9+00").unwrap_or_default();
        let b = normalize_timestamp("2026-03-01 10:20:31+00").unwrap_or_default();
        assert!(a < b);
    }
}

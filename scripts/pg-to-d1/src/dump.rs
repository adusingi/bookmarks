//! `pg_dump --data-only` (plain format): the `COPY … FROM stdin;` blocks of
//! `categories` and `resources`, and the `setval` of their id sequences.
//! Other tables (for example drizzle's migration log) are skipped.

use std::collections::HashMap;

use crate::ImportError;
use crate::model::{CategoryRow, Dataset, ResourceRow};

/// Undo the `COPY` text escapes of one field; `None` for `\N` (NULL).
fn unescape(field: &str, line: usize) -> Result<Option<String>, ImportError> {
    if field == "\\N" {
        return Ok(None);
    }
    let err = |what: &str| ImportError(format!("line {line}: {what}"));
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if b != b'\\' {
            out.push(b);
            continue;
        }
        let e = *bytes
            .get(i)
            .ok_or_else(|| err("field ends with a backslash"))?;
        i += 1;
        match e {
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(0x0b),
            b'0'..=b'7' => {
                let mut v = u32::from(e - b'0');
                for _ in 0..2 {
                    match bytes.get(i) {
                        Some(d @ b'0'..=b'7') => {
                            v = v * 8 + u32::from(d - b'0');
                            i += 1;
                        }
                        _ => break,
                    }
                }
                out.push(u8::try_from(v).map_err(|_| err("octal escape out of range"))?);
            }
            b'x' => {
                let mut v = 0u8;
                let mut n = 0;
                while n < 2 {
                    match bytes.get(i).and_then(|d| char::from(*d).to_digit(16)) {
                        Some(d) => {
                            v = v * 16 + u8::try_from(d).map_err(|_| err("bad hex escape"))?;
                            i += 1;
                            n += 1;
                        }
                        None => break,
                    }
                }
                if n == 0 {
                    return Err(err("\\x without hex digits"));
                }
                out.push(v);
            }
            other => out.push(other),
        }
    }
    String::from_utf8(out)
        .map(Some)
        .map_err(|_| err("field is not UTF-8"))
}

/// Parse a Postgres `text[]` literal such as `{a,"b c","d\"e"}`.
pub(crate) fn parse_array(text: &str) -> Result<Vec<String>, String> {
    let inner = text
        .strip_prefix('{')
        .and_then(|t| t.strip_suffix('}'))
        .ok_or_else(|| format!("not an array literal: {text}"))?;
    let mut items = Vec::new();
    if inner.is_empty() {
        return Ok(items);
    }
    let mut chars = inner.chars().peekable();
    loop {
        let mut item = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            loop {
                match chars.next() {
                    Some('\\') => item.push(chars.next().ok_or("array ends in an escape")?),
                    Some('"') => break,
                    Some(c) => item.push(c),
                    None => return Err("unterminated quoted array element".into()),
                }
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c == ',' {
                    break;
                }
                item.push(c);
                chars.next();
            }
            if item == "NULL" {
                return Err("array has a NULL element".into());
            }
        }
        items.push(item);
        match chars.next() {
            Some(',') => {}
            None => return Ok(items),
            Some(c) => return Err(format!("unexpected {c:?} in array")),
        }
    }
}

/// `COPY public.resources (id, url, …) FROM stdin;` → ("resources", columns).
fn copy_header(line: &str) -> Option<(String, Vec<String>)> {
    let rest = line.strip_prefix("COPY ")?.strip_suffix(" FROM stdin;")?;
    let (table, cols) = rest.split_once(" (")?;
    let table = table.rsplit('.').next()?.trim_matches('"').to_owned();
    let cols = cols.strip_suffix(')')?;
    let cols = cols
        .split(", ")
        .map(|c| c.trim_matches('"').to_owned())
        .collect();
    Some((table, cols))
}

/// `SELECT pg_catalog.setval('public.resources_id_seq', 42, true);`
fn setval(line: &str) -> Option<(String, i64)> {
    let rest = line.strip_prefix("SELECT pg_catalog.setval('")?;
    let (seq, rest) = rest.split_once("', ")?;
    let (value, rest) = rest.split_once(", ")?;
    let called = rest.starts_with("true");
    let value: i64 = value.parse().ok()?;
    let seq = seq.rsplit('.').next()?.trim_matches('"').to_owned();
    Some((seq, if called { value } else { value - 1 }))
}

type Fields = HashMap<String, Option<String>>;

fn need(fields: &Fields, col: &str, line: usize) -> Result<String, ImportError> {
    fields
        .get(col)
        .cloned()
        .flatten()
        .ok_or_else(|| ImportError(format!("line {line}: {col} is missing or NULL")))
}

fn int(fields: &Fields, col: &str, line: usize) -> Result<i64, ImportError> {
    need(fields, col, line)?
        .parse()
        .map_err(|_| ImportError(format!("line {line}: {col} is not an integer")))
}

fn category(f: &Fields, line: usize) -> Result<CategoryRow, ImportError> {
    let seeded = match need(f, "seeded", line)?.as_str() {
        "t" => true,
        "f" => false,
        other => return Err(ImportError(format!("line {line}: seeded is {other:?}"))),
    };
    Ok(CategoryRow {
        id: int(f, "id", line)?,
        name: need(f, "name", line)?,
        slug: need(f, "slug", line)?,
        seeded,
        created_at: need(f, "created_at", line)?,
    })
}

fn resource(f: &Fields, line: usize) -> Result<ResourceRow, ImportError> {
    let tags = parse_array(&need(f, "tags", line)?)
        .map_err(|e| ImportError(format!("line {line}: tags: {e}")))?;
    Ok(ResourceRow {
        id: int(f, "id", line)?,
        url: need(f, "url", line)?,
        title: need(f, "title", line)?,
        description: f.get("description").cloned().flatten(),
        category_id: int(f, "category_id", line)?,
        kind: need(f, "type", line)?,
        tags,
        slug: need(f, "slug", line)?,
        created_at: need(f, "created_at", line)?,
    })
}

/// Parse a plain-format `pg_dump --data-only`.
///
/// # Errors
/// [`ImportError`] naming the line of the first unreadable row, or when a
/// table is missing.
pub fn parse_dump(text: &str) -> Result<Dataset, ImportError> {
    let mut data = Dataset::default();
    let mut seen = (false, false);
    let mut lines = text.lines().enumerate();
    while let Some((_, line)) = lines.next() {
        if let Some((seq, value)) = setval(line) {
            match seq.as_str() {
                "categories_id_seq" => data.categories_seq = Some(value),
                "resources_id_seq" => data.resources_seq = Some(value),
                _ => {}
            }
            continue;
        }
        let Some((table, cols)) = copy_header(line) else {
            continue;
        };
        for (n, row) in lines.by_ref() {
            let line = n + 1;
            if row == "\\." {
                break;
            }
            let values: Vec<&str> = row.split('\t').collect();
            if values.len() != cols.len() {
                return Err(ImportError(format!(
                    "line {line}: {} fields, expected {}",
                    values.len(),
                    cols.len()
                )));
            }
            let mut fields = Fields::new();
            for (col, raw) in cols.iter().zip(values) {
                fields.insert(col.clone(), unescape(raw, line)?);
            }
            match table.as_str() {
                "categories" => data.categories.push(category(&fields, line)?),
                "resources" => data.resources.push(resource(&fields, line)?),
                _ => {}
            }
        }
        match table.as_str() {
            "categories" => seen.0 = true,
            "resources" => seen.1 = true,
            _ => {}
        }
    }
    if !seen.0 || !seen.1 {
        return Err(ImportError(
            "the dump has no COPY block for categories and resources (use pg_dump --data-only, plain format)".into(),
        ));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_escapes_and_arrays() {
        assert_eq!(
            unescape("a\\tb\\nc\\\\d", 1).ok().flatten().as_deref(),
            Some("a\tb\nc\\d")
        );
        assert_eq!(unescape("\\N", 1).ok(), Some(None));
        assert_eq!(
            unescape("caf\\303\\251", 1).ok().flatten().as_deref(),
            Some("café")
        );
        assert_eq!(unescape("\\x41", 1).ok().flatten().as_deref(), Some("A"));
        assert_eq!(
            parse_array(r#"{technology,"rust lang","with \"quote\"","comma, here"}"#).ok(),
            Some(vec![
                "technology".to_owned(),
                "rust lang".to_owned(),
                "with \"quote\"".to_owned(),
                "comma, here".to_owned()
            ])
        );
        assert_eq!(parse_array("{}").ok(), Some(Vec::new()));
        assert!(parse_array("{a,NULL}").is_err());
        assert_eq!(
            setval("SELECT pg_catalog.setval('public.resources_id_seq', 42, true);"),
            Some(("resources_id_seq".to_owned(), 42))
        );
    }
}

//! Text for people, chosen by the shape of the result (so a new tool with
//! a known shape prints well, and any other prints as indented JSON).

use serde_json::Value;

const TITLE_WIDTH: usize = 50;
const URL_WIDTH: usize = 60;

/// The result `v` as text.
pub fn human(v: &Value, color: bool) -> String {
    let style = Style { color };
    if let Some(items) = v["bookmarks"].as_array() {
        return page(items, v, style);
    }
    if let Some(items) = v["categories"].as_array() {
        return categories(items, style);
    }
    if v["bookmark"].is_object() && v["created"].is_boolean() {
        return saved(v, style);
    }
    if v["deleted"].as_bool() == Some(true) {
        return format!("deleted bookmark {}", v["id"]);
    }
    if v["url"].is_string() && v["slug"].is_string() {
        return bookmark(v, style);
    }
    if v["name"].is_string() && v["slug"].is_string() {
        return format!(
            "category {}: {} ({})",
            v["id"],
            s(&v["name"]),
            s(&v["slug"])
        );
    }
    serde_json::to_string_pretty(v).unwrap_or_default()
}

#[derive(Clone, Copy)]
struct Style {
    color: bool,
}

impl Style {
    fn bold(self, text: &str) -> String {
        if self.color {
            format!("\x1b[1m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
    fn dim(self, text: &str) -> String {
        if self.color {
            format!("\x1b[2m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

/// A string value, or empty.
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// `text` cut to `width` characters (with `…`), padded to `width`.
fn cell(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count > width {
        let cut: String = text.chars().take(width.saturating_sub(1)).collect();
        format!("{cut}…")
    } else {
        format!("{text}{}", " ".repeat(width - count))
    }
}

/// Rows as aligned columns; the last column is not padded.
fn table(header: &[&str], rows: &[Vec<String>], max: &[usize], style: Style) -> String {
    let mut widths: Vec<usize> = header.iter().map(|h| h.chars().count()).collect();
    for row in rows {
        for (i, c) in row.iter().enumerate() {
            widths[i] = widths[i].max(c.chars().count()).min(max[i]);
        }
    }
    let line = |cells: Vec<String>| -> String {
        let last = cells.len() - 1;
        let parts: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i == last {
                    cell(c, max[i]).trim_end().to_owned()
                } else {
                    cell(c, widths[i])
                }
            })
            .collect();
        parts.join("  ").trim_end().to_owned()
    };
    let mut out = style.bold(&line(header.iter().map(|h| (*h).to_owned()).collect()));
    out.push('\n');
    for row in rows {
        out.push_str(&line(row.clone()));
        out.push('\n');
    }
    out
}

fn page(items: &[Value], v: &Value, style: Style) -> String {
    if items.is_empty() {
        return format!("no bookmarks (total {})", v["total"]);
    }
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|b| {
            vec![
                b["id"].to_string(),
                s(&b["category"]["slug"]).to_owned(),
                s(&b["title"]).to_owned(),
                s(&b["url"]).to_owned(),
            ]
        })
        .collect();
    let mut out = table(
        &["ID", "CATEGORY", "TITLE", "URL"],
        &rows,
        &[10, 20, TITLE_WIDTH, URL_WIDTH],
        style,
    );
    let offset = v["offset"].as_u64().unwrap_or(0);
    let shown = items.len() as u64;
    let total = v["total"].as_u64().unwrap_or(shown);
    let mut footer = format!("{}–{} of {total}", offset + 1, offset + shown);
    if offset + shown < total {
        footer.push_str(&format!("; next page: --offset {}", offset + shown));
    }
    out.push_str(&style.dim(&footer));
    out
}

fn categories(items: &[Value], style: Style) -> String {
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|c| {
            vec![
                c["id"].to_string(),
                s(&c["slug"]).to_owned(),
                c["count"].to_string(),
                s(&c["name"]).to_owned(),
            ]
        })
        .collect();
    table(
        &["ID", "SLUG", "COUNT", "NAME"],
        &rows,
        &[10, 50, 8, 100],
        style,
    )
}

fn bookmark(b: &Value, style: Style) -> String {
    let tags: Vec<&str> = b["tags"]
        .as_array()
        .map(|t| t.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let fields = [
        ("id", b["id"].to_string()),
        ("title", s(&b["title"]).to_owned()),
        ("url", s(&b["url"]).to_owned()),
        ("description", s(&b["description"]).to_owned()),
        ("category", s(&b["category"]["slug"]).to_owned()),
        ("tags", tags.join(", ")),
        ("slug", s(&b["slug"]).to_owned()),
        ("created", s(&b["createdAt"]).to_owned()),
    ];
    let mut out = String::new();
    for (k, v) in fields {
        out.push_str(&format!("{} {v}\n", style.bold(&format!("{k}:"))));
    }
    out
}

fn saved(v: &Value, style: Style) -> String {
    let verb = if v["created"].as_bool() == Some(true) {
        "saved"
    } else {
        "updated (already saved)"
    };
    let mut out = format!("{verb}\n{}", bookmark(&v["bookmark"], style));
    if let Some(notes) = v["enrichment"]["notes"].as_array() {
        for note in notes.iter().filter_map(Value::as_str) {
            out.push_str(&style.dim(&format!("note: {note}")));
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn b(id: i64, title: &str) -> Value {
        json!({"id": id, "url": "https://example.com/", "title": title, "description": null,
               "type": "Link", "tags": ["technology"], "slug": "example-1a2b3c4",
               "createdAt": "2026-12-06T00:00:00.000000Z",
               "category": {"id": 1, "name": "Technology", "slug": "technology"}})
    }

    #[test]
    fn shapes_pick_the_renderer() {
        let page = json!({"bookmarks": [b(1, "One")], "total": 3, "limit": 1, "offset": 0});
        let text = human(&page, false);
        assert!(text.starts_with("ID"));
        assert!(text.contains("1–1 of 3; next page: --offset 1"));
        assert!(human(&b(7, "Seven"), false).contains("title: Seven"));
        let saved = json!({"bookmark": b(2, "Two"), "created": true,
                           "enrichment": {"titleSource": "page", "categorySource": "fallback", "notes": ["No AI"]}});
        let text = human(&saved, false);
        assert!(text.starts_with("saved\n") && text.contains("note: No AI"));
        assert_eq!(
            human(&json!({"id": 3, "deleted": true}), false),
            "deleted bookmark 3"
        );
        assert_eq!(human(&json!({"other": 1}), false), "{\n  \"other\": 1\n}");
        let long = "x".repeat(80);
        assert!(
            human(
                &json!({"bookmarks": [b(1, &long)], "total": 1, "offset": 0}),
                false
            )
            .contains('…')
        );
    }

    #[test]
    fn no_escape_codes_without_color() {
        let page = json!({"bookmarks": [b(1, "One")], "total": 1, "offset": 0});
        assert!(!human(&page, false).contains('\x1b'));
        assert!(human(&page, true).contains('\x1b'));
    }
}

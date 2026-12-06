//! OKF v0.1 markdown rendering, byte-identical to `lib/okf/render.ts`.
//! Link concepts carry a `type` in frontmatter; `index.md` files are reserved
//! navigation files, not concepts. Links are bundle-root-relative.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::js::{collapse_js_space, js_trim, js_trim_end, json_quote, utf16_cut, utf16_len};

/// Longest one-line frontmatter description, in UTF-16 code units.
const ONE_LINE_MAX: usize = 160;

/// A category as the renderer needs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RenderCategory {
    /// Display name.
    pub name: String,
    /// URL and folder slug.
    pub slug: String,
}

/// A stored link as the renderer needs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RenderLink {
    /// The link URL.
    pub url: String,
    /// The title.
    pub title: String,
    /// The description, if any.
    pub description: Option<String>,
    /// The concept type, written as is (normally `Link`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Tags.
    pub tags: Vec<String>,
    /// The concept slug (file basename).
    pub slug: String,
    /// The creation time, written as is.
    pub created_at: String,
    /// The link's category.
    pub category: RenderCategory,
}

/// A category with its number of links, for the root index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PopulatedCategory {
    /// The category.
    pub category: RenderCategory,
    /// How many links it has.
    pub count: usize,
}

/// File name of a link concept: `<slug>.md`.
#[must_use]
pub fn link_file_name(link: &RenderLink) -> String {
    format!("{}.md", link.slug)
}

fn yaml_string_array(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|v| json_quote(v)).collect();
    format!("[{}]", items.join(", "))
}

/// Collapse a (possibly multi-line) description to one line of at most 160
/// UTF-16 code units, ending with `…` when cut, as a quoted YAML scalar.
///
/// When the cut splits a surrogate pair, `JSON.stringify` writes the lone
/// half as a `\udXXX` escape; this does the same, for byte parity.
fn one_line_quoted(value: &str) -> String {
    let collapsed = collapse_js_space(value);
    let flat = js_trim(&collapsed);
    if utf16_len(flat) <= ONE_LINE_MAX {
        return json_quote(flat);
    }
    match utf16_cut(flat, ONE_LINE_MAX - 1) {
        (cut, None) => json_quote(&format!("{}…", js_trim_end(&cut))),
        (cut, Some(high)) => {
            let quoted = json_quote(&cut);
            let open = &quoted[..quoted.len() - 1];
            format!("{open}\\u{high:04x}…\"")
        }
    }
}

fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// Render one link as an OKF concept file.
#[must_use]
pub fn render_link_concept(link: &RenderLink) -> String {
    let description = link.description.as_deref().filter(|d| !d.is_empty());
    let mut fm = vec![
        "---".to_owned(),
        format!("type: {}", link.kind),
        format!("title: {}", json_quote(&link.title)),
    ];
    if let Some(d) = description {
        fm.push(format!("description: {}", one_line_quoted(d)));
    }
    fm.push(format!("resource: {}", json_quote(&link.url)));
    fm.push(format!("category: {}", json_quote(&link.category.slug)));
    fm.push(format!("tags: {}", yaml_string_array(&link.tags)));
    fm.push(format!("slug: {}", json_quote(&link.slug)));
    fm.push(format!("timestamp: {}", link.created_at));
    fm.push("---".to_owned());

    let mut body = vec![
        String::new(),
        format!("# {}", link.title),
        String::new(),
        format!("<{}>", link.url),
        String::new(),
    ];
    if let Some(d) = description {
        body.push(js_trim(d).to_owned());
        body.push(String::new());
    }
    body.push(format!(
        "**Category:** [{}](/{}/index.md)",
        link.category.name, link.category.slug
    ));
    body.push(String::new());

    format!("{}\n{}", fm.join("\n"), body.join("\n"))
}

/// Render a category's `index.md`.
#[must_use]
pub fn render_category_index(category: &RenderCategory, links: &[RenderLink]) -> String {
    let n = links.len();
    let mut lines = vec![
        format!("# {}", category.name),
        String::new(),
        format!("{n} link{} in this category.", plural(n, "", "s")),
        String::new(),
    ];
    for link in links {
        lines.push(format!(
            "- [{}](/{}/{}) — <{}>",
            link.title,
            category.slug,
            link_file_name(link),
            link.url
        ));
    }
    lines.push(String::new());
    lines.push("[← All categories](/index.md)".to_owned());
    lines.push(String::new());
    lines.join("\n")
}

/// Render the bundle root `index.md`.
#[must_use]
pub fn render_root_index(
    source_label: &str,
    generated_at: &str,
    populated: &[PopulatedCategory],
    total_links: usize,
) -> String {
    let cats = populated.len();
    let mut lines = vec![
        "# Bookmarks — Knowledge Bundle".to_owned(),
        String::new(),
        format!(
            "OKF v0.1 bundle of curated links from {source_label}. \
             One markdown file per link, grouped into a folder per category."
        ),
        String::new(),
        format!(
            "_Generated {generated_at} — {total_links} link{} across {cats} categor{}._",
            plural(total_links, "", "s"),
            plural(cats, "y", "ies"),
        ),
        String::new(),
        "## Categories".to_owned(),
        String::new(),
    ];
    for PopulatedCategory { category, count } in populated {
        lines.push(format!(
            "- [{}](/{}/index.md) — {count} link{}",
            category.name,
            category.slug,
            plural(*count, "", "s")
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

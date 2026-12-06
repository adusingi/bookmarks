//! Title and description from a page's HTML (the pure part of the TS
//! `scrapeOg`, now `parseHtmlMetadata` in `agent/parser.ts`).
//!
//! The parser is `lol_html`, a streaming HTML tokenizer: it reads at most
//! [`MAX_HTML_BYTES`] and stops at `</head>` or `<body>`, so the CPU cost is
//! bounded by the size of the `<head>`, not of the page.

use std::cell::RefCell;

use lol_html::html_content::Element;
use lol_html::{HtmlRewriter, Settings, element, end_tag, text};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::domain;
use crate::js::js_trim;

/// The most HTML bytes [`parse_html_metadata`] reads. Longer input is cut
/// (at a character boundary) before parsing.
pub const MAX_HTML_BYTES: usize = 512 * 1024;

/// What a page says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PageMetadata {
    /// The title; never missing (falls back to the URL's domain).
    pub title: String,
    /// The description, if the page has one.
    pub description: Option<String>,
}

/// The meta tags and title text seen in the `<head>`, still raw (entities
/// not decoded).
#[derive(Default)]
struct Raw {
    /// `content` of the first `meta[property="og:title"], meta[name="title"]`.
    og_title: Option<Option<String>>,
    /// `content` of the first `meta[property="og:description"], meta[name="description"]`.
    og_description: Option<Option<String>>,
    /// `content` of the first `meta[name="description"]`.
    name_description: Option<Option<String>>,
    /// Text of every `<title>`, concatenated (cheerio's `.text()`).
    title: String,
}

impl Raw {
    fn meta(&mut self, el: &Element) {
        let property = el.get_attribute("property");
        let name = el.get_attribute("name");
        let is = |attr: &Option<String>, value: &str| attr.as_deref() == Some(value);
        let content = || el.get_attribute("content");
        if self.og_title.is_none() && (is(&property, "og:title") || is(&name, "title")) {
            self.og_title = Some(content());
        }
        if self.og_description.is_none()
            && (is(&property, "og:description") || is(&name, "description"))
        {
            self.og_description = Some(content());
        }
        if self.name_description.is_none() && is(&name, "description") {
            self.name_description = Some(content());
        }
    }
}

/// The HTML parser normalises CR LF and lone CR to LF before tokenizing.
fn normalize_newlines(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

/// A decoded, JS-trimmed, non-empty attribute value (`attr()?.trim() || null`).
fn attr_value(raw: Option<Option<String>>) -> Option<String> {
    let raw = raw.flatten()?;
    let decoded = htmlize::unescape_attribute(normalize_newlines(&raw));
    let trimmed = js_trim(&decoded);
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Cut `html` to at most [`MAX_HTML_BYTES`] at a character boundary.
fn bounded(html: &str) -> &str {
    if html.len() <= MAX_HTML_BYTES {
        return html;
    }
    let mut end = MAX_HTML_BYTES;
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    &html[..end]
}

fn scan_head(html: &str) -> Raw {
    let raw = RefCell::new(Raw::default());
    let settings = Settings::new()
        .with_strict(false)
        .append_element_content_handler(element!("meta", |el| {
            raw.borrow_mut().meta(el);
            Ok(())
        }))
        .append_element_content_handler(text!("title", |chunk| {
            raw.borrow_mut().title.push_str(chunk.as_str());
            Ok(())
        }))
        .append_element_content_handler(element!("head", |el| {
            // `</head>` ends the scan. The error is the stop signal.
            el.on_end_tag(end_tag!(|_| Err("end of head".into())))
        }))
        .append_element_content_handler(element!("body", |_| Err("start of body".into())));
    {
        let mut rewriter = HtmlRewriter::new(settings, |_: &[u8]| {});
        // An error here is the stop signal or malformed input past what was
        // already collected; either way, keep what the head gave.
        if rewriter.write(bounded(html).as_bytes()).is_ok() {
            let _ = rewriter.end();
        }
    }
    raw.into_inner()
}

/// Title and description of a page, from its HTML.
///
/// Rules, as in the TS code: the title is the first
/// `meta[property="og:title"]`/`meta[name="title"]` content, else the
/// `<title>` text, else [`domain`]`(url)`. The description is the first
/// `meta[property="og:description"]`/`meta[name="description"]` content,
/// else the first `meta[name="description"]` content. Values are entity
/// decoded and trimmed; empty values count as missing.
///
/// Only the `<head>` is read (see the module docs); the crate README lists
/// where this differs from cheerio on unusual HTML.
#[must_use]
pub fn parse_html_metadata(html: &str, url: &str) -> PageMetadata {
    let raw = scan_head(html);
    let title_text = htmlize::unescape(normalize_newlines(&raw.title));
    let title = attr_value(raw.og_title)
        .or_else(|| {
            let t = js_trim(&title_text);
            (!t.is_empty()).then(|| t.to_owned())
        })
        .unwrap_or_else(|| domain(url));
    let description = attr_value(raw.og_description).or_else(|| attr_value(raw.name_description));
    PageMetadata { title, description }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_end_of_head() {
        let html = "<head><title>A</title></head><meta name=description content=late>";
        let meta = parse_html_metadata(html, "https://example.com");
        assert_eq!(meta.title, "A");
        assert_eq!(meta.description, None);
    }

    #[test]
    fn input_is_bounded() {
        let filler = "<!-- x -->".repeat(MAX_HTML_BYTES / 10 + 1);
        let html = format!("<head>{filler}<title>Too late</title></head>");
        let meta = parse_html_metadata(&html, "https://www.example.com/x");
        assert_eq!(meta.title, "example.com");
    }

    #[test]
    fn bounded_cuts_at_char_boundary() {
        let html = format!("{}é", "a".repeat(MAX_HTML_BYTES - 1));
        assert_eq!(bounded(&html).len(), MAX_HTML_BYTES - 1);
    }
}

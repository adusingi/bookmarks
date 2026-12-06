//! Plain HTTP request and response values, free of the Workers runtime.
//! The glue converts to and from `worker` types, so every route is tested
//! natively with `cargo test`.

use serde::Serialize;
use url::Url;

/// Largest request body the Worker reads (64 KiB, see
/// [`bookmarks_tools::rest::MAX_BODY_BYTES`]). The glue stops reading there.
pub const MAX_BODY_BYTES: usize = bookmarks_tools::rest::MAX_BODY_BYTES;

/// An incoming request, reduced to what the routes need.
#[derive(Debug, Clone)]
pub struct Request {
    /// The method name, upper case (`GET`, `POST`, …).
    pub method: String,
    /// The full request URL.
    pub url: Url,
    /// The body (empty for `GET`). Longer than [`MAX_BODY_BYTES`] means "too large".
    pub body: Vec<u8>,
    /// Request headers, names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Request {
    /// A request with no headers and an empty body.
    #[must_use]
    pub fn new(method: &str, url: Url) -> Self {
        Self {
            method: method.to_owned(),
            url,
            body: Vec::new(),
            headers: Vec::new(),
        }
    }

    /// The value of header `name` (any case).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Add a header.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers
            .push((name.to_ascii_lowercase(), value.to_owned()));
        self
    }

    /// The first value of query parameter `name`, decoded.
    #[must_use]
    pub fn query(&self, name: &str) -> Option<String> {
        self.url
            .query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    }

    /// Every query pair, decoded, in order.
    #[must_use]
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        self.url
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect()
    }

    /// The client IP (`CF-Connecting-IP`), the rate-limit key.
    #[must_use]
    pub fn client_ip(&self) -> &str {
        self.header("cf-connecting-ip").unwrap_or("anonymous")
    }
}

/// A response the Worker builds itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    /// HTTP status code.
    pub status: u16,
    /// Header names (lower case) and values, in order.
    pub headers: Vec<(&'static str, String)>,
    /// The body bytes.
    pub body: Vec<u8>,
}

impl Response {
    /// A response with no headers and an empty body.
    #[must_use]
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// A JSON response (`application/json`), like `NextResponse.json`.
    #[must_use]
    pub fn json<T: Serialize>(status: u16, value: &T) -> Self {
        // Serializing our own types cannot fail; fall back to `null` anyway.
        let body = serde_json::to_vec(value).unwrap_or_else(|_| b"null".to_vec());
        Self::empty(status)
            .header("content-type", "application/json")
            .with_body(body)
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// Replace the body.
    #[must_use]
    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self
    }

    /// The first value of header `name` (lower case).
    #[must_use]
    pub fn header_value(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

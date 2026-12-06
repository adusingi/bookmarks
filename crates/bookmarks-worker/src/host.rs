//! What the routes need from the platform: D1, outbound HTTP, the edge
//! cache, the rate limiter, the clock and Worker variables.
//!
//! The Worker implements [`Host`] over the Workers runtime (`glue/`); tests
//! implement it over SQLite (`rusqlite`) running the same migrations and the
//! same SQL. Implementations log failure details themselves and return an
//! opaque [`HostError`], so details never reach a response.

use async_trait::async_trait;
use serde_json::{Map, Value};

use crate::usage::DataPoint;

/// A platform failure. The detail was already logged by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    /// The database failed.
    Storage,
    /// A write broke a `UNIQUE` or foreign-key constraint.
    Constraint,
    /// An outbound request failed (network, DNS, TLS) or sent a bad status.
    Upstream,
    /// An outbound request took longer than its timeout.
    Timeout,
}

/// A value bound to a SQL parameter (`?1`, `?2`, …).
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    /// `NULL`
    Null,
    /// An integer (ids stay far below 2^53, the D1 limit).
    Integer(i64),
    /// Text.
    Text(String),
}

impl From<i64> for SqlValue {
    fn from(v: i64) -> Self {
        Self::Integer(v)
    }
}

impl From<&str> for SqlValue {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

impl From<String> for SqlValue {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

impl From<Option<String>> for SqlValue {
    fn from(v: Option<String>) -> Self {
        v.map_or(Self::Null, Self::Text)
    }
}

/// One result row: column name to JSON value (integers, text or null).
pub type Row = Map<String, Value>;

/// An outbound HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbound {
    /// `GET` or `POST`.
    pub method: &'static str,
    /// The URL.
    pub url: String,
    /// Request headers.
    pub headers: Vec<(&'static str, String)>,
    /// The body (`POST`).
    pub body: Option<String>,
    /// Give up after this many milliseconds.
    pub timeout_ms: u32,
    /// Read at most this many bytes of the response body.
    pub max_bytes: usize,
}

impl Outbound {
    /// A `GET` with a timeout and a body cap.
    #[must_use]
    pub fn get(url: impl Into<String>, timeout_ms: u32, max_bytes: usize) -> Self {
        Self {
            method: "GET",
            url: url.into(),
            headers: Vec::new(),
            body: None,
            timeout_ms,
            max_bytes,
        }
    }

    /// A `POST` of `body` with a timeout and a response body cap.
    #[must_use]
    pub fn post(url: impl Into<String>, body: String, timeout_ms: u32, max_bytes: usize) -> Self {
        Self {
            method: "POST",
            body: Some(body),
            ..Self::get(url, timeout_ms, max_bytes)
        }
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}

/// The response to an [`Outbound`] request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbound {
    /// HTTP status.
    pub status: u16,
    /// The body, at most `max_bytes`.
    pub body: Vec<u8>,
    /// True when the body was longer than `max_bytes` and was cut.
    pub truncated: bool,
}

impl Inbound {
    /// True for a 2xx status.
    #[must_use]
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// The platform services one request may use. Single-threaded, like a Worker.
#[async_trait(?Send)]
pub trait Host {
    /// Run a `SELECT` (or `… RETURNING`) and return its rows.
    async fn query(&self, sql: &str, params: &[SqlValue]) -> Result<Vec<Row>, HostError>;

    /// Run a write; returns the number of changed rows.
    async fn execute(&self, sql: &str, params: &[SqlValue]) -> Result<u64, HostError>;

    /// Send an outbound request (follows redirects).
    async fn fetch(&self, req: &Outbound) -> Result<Inbound, HostError>;

    /// `GET` a URL as text, served from the edge cache when a copy younger
    /// than `ttl_seconds` exists (Next's `revalidate`). Non-2xx is an error.
    async fn fetch_cached(
        &self,
        url: &str,
        timeout_ms: u32,
        ttl_seconds: u32,
    ) -> Result<String, HostError>;

    /// Send an outbound request after the response, without waiting for it
    /// (`ctx.waitUntil`). The host logs a failure or a non-2xx status. Used
    /// for the sign-in email, so the reply takes the same time for every
    /// address.
    fn fetch_in_background(&self, req: Outbound);

    /// Count one API call for `key`; false when the caller is over the limit.
    async fn rate_limit(&self, key: &str) -> Result<bool, HostError>;

    /// Count one sign-in attempt for `key` against the stricter sign-in
    /// limit; false when the caller is over it.
    async fn rate_limit_auth(&self, key: &str) -> Result<bool, HostError>;

    /// Milliseconds since 1970-01-01T00:00:00Z.
    fn now_ms(&self) -> i64;

    /// A Worker variable or secret; `None` when it is not set or empty.
    fn var(&self, name: &str) -> Option<String>;

    /// Log a line (`console.log` in the Worker).
    fn log(&self, line: &str);

    /// Write one usage data point (Workers Analytics Engine, ticket 09)
    /// without waiting. Never fails: without the binding (tests, a
    /// self-hosted copy that did not add it) or on an error it does nothing
    /// but log.
    fn write_usage(&self, point: &DataPoint);
}

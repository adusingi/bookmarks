//! A tool call as an HTTP request, from the tool's REST binding. Pure (no
//! I/O), so the argument → request mapping is unit-tested.

use bookmarks_tools::{Method, RestInput, RestOutput, Scope, ToolDef};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value};

use crate::args::{Field, Loc};
use crate::error::CliError;

/// Everything but the RFC 3986 unreserved characters is percent-encoded
/// (so `/`, `?` and `#` in a value cannot change the route).
const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The request a command sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiRequest {
    /// The HTTP method.
    pub method: Method,
    /// The path with its parameters filled in (percent-encoded).
    pub path: String,
    /// The query parameters, in registry order.
    pub query: Vec<(String, String)>,
    /// The JSON body (tools with a JSON body only).
    pub body: Option<Value>,
    /// True when the tool needs owner auth (a token).
    pub write: bool,
    /// True when the route returns a zip unless JSON is asked for.
    pub zip: bool,
}

impl ApiRequest {
    /// The full URL on `server` (an origin without a trailing slash).
    pub fn url(&self, server: &str) -> String {
        let mut url = format!("{server}{}", self.path);
        if !self.query.is_empty() {
            let query: String = form_urlencoded_pairs(&self.query);
            url.push('?');
            url.push_str(&query);
        }
        url
    }
}

fn form_urlencoded_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                utf8_percent_encode(k, UNRESERVED),
                utf8_percent_encode(v, UNRESERVED)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// The text of a path or query value.
fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Build the request of `tool` from field values.
///
/// # Errors
/// `usage_error` when a path parameter has no value.
pub fn build(tool: &ToolDef, values: &[(Field, Value)]) -> Result<ApiRequest, CliError> {
    let mut path = String::new();
    for (i, segment) in tool.rest.path.split('/').enumerate() {
        if i > 0 {
            path.push('/');
        }
        match segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            Some(name) => {
                let value = values
                    .iter()
                    .find(|(f, _)| f.loc == Loc::Path && f.name == name)
                    .map(|(_, v)| text(v))
                    .filter(|v| !v.is_empty())
                    .ok_or_else(|| CliError::usage(format!("Missing value for <{name}>")))?;
                path.push_str(&utf8_percent_encode(&value, UNRESERVED).to_string());
            }
            None => path.push_str(segment),
        }
    }
    let query = values
        .iter()
        .filter(|(f, _)| f.loc == Loc::Query)
        .map(|(f, v)| (f.name.clone(), text(v)))
        .collect();
    let body = match tool.rest.input {
        RestInput::JsonBody => Some(Value::Object(
            values
                .iter()
                .filter(|(f, _)| f.loc == Loc::Body)
                .map(|(f, v)| (f.name.clone(), v.clone()))
                .collect::<Map<String, Value>>(),
        )),
        RestInput::Query(_) => None,
    };
    Ok(ApiRequest {
        method: tool.rest.method,
        path,
        query,
        body,
        write: tool.scope == Scope::Write,
        zip: tool.rest.output == RestOutput::Zip,
    })
}

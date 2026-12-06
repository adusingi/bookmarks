//! The HTTP client: one `/api/v1` call, the envelope unwrapped.

use std::time::Duration;

use bookmarks_tools::Method;
use serde::Deserialize;
use serde_json::value::RawValue;

use crate::error::CliError;
use crate::request::ApiRequest;

/// `User-Agent` of every request.
pub const USER_AGENT: &str = concat!("bookmarks-cli/", env!("CARGO_PKG_VERSION"));
/// Header that tells the server's metrics which interface called (ticket 09).
pub const SURFACE_HEADER: (&str, &str) = ("X-Bookmarks-Surface", "cli");
/// Time to set up a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Time for a whole call. A save may read the page (10 s) and ask the AI
/// provider (20 s) before it answers.
const TIMEOUT: Duration = Duration::from_secs(90);

/// A client for one server.
pub struct Client {
    http: reqwest::blocking::Client,
    server: String,
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    data: Option<Box<RawValue>>,
    #[serde(default)]
    error: Option<ErrorBody>,
}

#[derive(Deserialize)]
struct ErrorBody {
    code: String,
    message: String,
}

impl Client {
    /// A client for `server` (an origin, no trailing slash).
    ///
    /// # Errors
    /// `client_error` when the TLS stack cannot start.
    pub fn new(server: &str) -> Result<Self, CliError> {
        let http = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| CliError::local("client_error", format!("HTTP client: {e}")))?;
        Ok(Self {
            http,
            server: server.to_owned(),
        })
    }

    /// The server origin.
    pub fn server(&self) -> &str {
        &self.server
    }

    /// Send `req` (with `token` as a bearer token when given) and return
    /// the `data` of the envelope, byte for byte.
    ///
    /// # Errors
    /// The server's error (exit code by status), or `network_error`.
    pub fn call(&self, req: &ApiRequest, token: Option<&str>) -> Result<Box<RawValue>, CliError> {
        let url = req.url(&self.server);
        let method = match req.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let mut builder = self
            .http
            .request(method, &url)
            .header(SURFACE_HEADER.0, SURFACE_HEADER.1)
            .header("Accept", "application/json");
        if let Some(token) = token {
            builder = builder.bearer_auth(token);
        }
        if let Some(body) = &req.body {
            builder = builder
                .header("Content-Type", "application/json")
                .body(body.to_string());
        }
        let res = builder
            .send()
            .map_err(|e| CliError::network(format!("{url}: {}", reqwest_reason(&e))))?;
        let status = res.status().as_u16();
        let retry_after = res
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = res
            .bytes()
            .map_err(|e| CliError::network(format!("{url}: {}", reqwest_reason(&e))))?;
        let envelope: Option<Envelope> = serde_json::from_slice(&bytes).ok();
        match envelope {
            Some(Envelope {
                data: Some(data), ..
            }) if (200..300).contains(&status) => Ok(data),
            Some(Envelope {
                error: Some(err), ..
            }) => {
                let mut out = CliError::from_status(status, &err.code, &err.message, &self.server);
                if let (429, Some(secs)) = (status, retry_after) {
                    out = out.hint(format!("wait {secs} s, then retry"));
                }
                Err(out)
            }
            // Not an API envelope (a proxy page, another site): a server
            // problem whatever the status, so exit 7, not 4 or 5.
            _ => {
                let mut err = CliError::network(format!(
                    "HTTP {status} from {url} is not a Bookmarks API answer"
                ))
                .hint("check --server: it must be a Bookmarks site, for example https://bookmarks.mobayilo.com");
                err.code = "unexpected_response".to_owned();
                err.status = Some(status);
                Err(err)
            }
        }
    }
}

/// The innermost cause of a reqwest error (for example "connection refused").
fn reqwest_reason(err: &reqwest::Error) -> String {
    let kind = if err.is_timeout() {
        "timed out"
    } else if err.is_connect() {
        "cannot connect"
    } else {
        "request failed"
    };
    let mut source: Option<&dyn std::error::Error> = std::error::Error::source(err);
    let mut last = None;
    while let Some(s) = source {
        last = Some(s.to_string());
        source = s.source();
    }
    match last {
        Some(cause) => format!("{kind} ({cause})"),
        None => kind.to_owned(),
    }
}

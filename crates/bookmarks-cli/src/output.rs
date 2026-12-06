//! Where results and errors go, and in which form.
//!
//! - `--json`: stdout gets the REST `data` exactly as the server sent it
//!   (one line); errors go to stderr as `{"error": {...}}`.
//! - Otherwise: text for people on stdout (tables, `key: value`), errors
//!   as one line on stderr with a hint.
//! - Colour only when stdout is a terminal and `NO_COLOR` is unset.

use std::io::{IsTerminal, Write};

use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::CliError;
use crate::render;
use crate::request::ApiRequest;

/// How to print.
#[derive(Debug, Clone, Copy)]
pub struct Output {
    /// `--json`.
    pub json: bool,
    /// ANSI colour on stdout.
    pub color: bool,
}

impl Output {
    /// The form for this process: JSON when asked, colour on a terminal
    /// without `NO_COLOR`.
    pub fn detect(json: bool) -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Self {
            json,
            color: !json && !no_color && std::io::stdout().is_terminal(),
        }
    }

    /// Print a tool result.
    pub fn data(&self, raw: &RawValue) {
        if self.json {
            println_out(raw.get());
            return;
        }
        let value: Value = serde_json::from_str(raw.get()).unwrap_or(Value::Null);
        println_out(render::human(&value, self.color).trim_end());
    }

    /// Print a value the CLI made itself (login, status, export summary).
    pub fn value(&self, value: &Value, human: &str) {
        if self.json {
            println_out(&value.to_string());
        } else {
            println_out(human.trim_end());
        }
    }

    /// Print an error on stderr.
    pub fn error(&self, err: &CliError) {
        let line = if self.json {
            serde_json::json!({ "error": err }).to_string()
        } else {
            let mut line = format!("error: {} ({})", err.message, err.code);
            if let Some(url) = &err.url {
                line = format!("error: {url}: {} ({})", err.message, err.code);
            }
            if let Some(hint) = &err.hint {
                line.push_str("; hint: ");
                line.push_str(hint);
            }
            line
        };
        let _ = writeln!(std::io::stderr(), "{line}");
    }

    /// A note for people on stderr (never with `--json`).
    pub fn note(&self, text: &str) {
        if !self.json {
            let _ = writeln!(std::io::stderr(), "{text}");
        }
    }

    /// `--dry-run`: the request that would be sent, the token hidden.
    pub fn dry_run(&self, req: &ApiRequest, server: &str, token: Option<&str>) {
        let url = req.url(server);
        let auth = token.map(|t| format!("Bearer {}", redact(t)));
        if self.json {
            let mut headers = serde_json::Map::new();
            headers.insert("Accept".into(), "application/json".into());
            headers.insert("X-Bookmarks-Surface".into(), "cli".into());
            if let Some(auth) = &auth {
                headers.insert("Authorization".into(), auth.clone().into());
            }
            if req.body.is_some() {
                headers.insert("Content-Type".into(), "application/json".into());
            }
            let out = serde_json::json!({
                "dryRun": true,
                "method": req.method.as_str(),
                "url": url,
                "headers": headers,
                "body": req.body,
            });
            println_out(&out.to_string());
            return;
        }
        let mut text = format!("{} {url}\n", req.method.as_str());
        match (&auth, req.write) {
            (Some(auth), _) => text.push_str(&format!("Authorization: {auth}\n")),
            (None, true) => text.push_str(
                "Authorization: (no token: the real call would fail; run bookmarks login)\n",
            ),
            (None, false) => {}
        }
        if let Some(body) = &req.body {
            text.push_str("Content-Type: application/json\n\n");
            text.push_str(&serde_json::to_string_pretty(body).unwrap_or_default());
        }
        println_out(text.trim_end());
        self.note("(dry run: nothing was sent)");
    }
}

/// `bkm_abcd…`: the prefix and 4 characters, as `/admin/tokens` shows them.
pub fn redact(token: &str) -> String {
    let head: String = token.chars().take(8).collect();
    format!("{head}…")
}

/// Print a line on stdout; a closed pipe (`| head`) is not an error.
pub(crate) fn println_out(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
}

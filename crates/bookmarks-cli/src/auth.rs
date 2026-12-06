//! `login`, `logout` and `status`: the commands that are not registry tools.

use std::io::{BufRead, IsTerminal};

use bookmarks_tools::{RestInput, Scope, TOOLS};
use clap::ArgMatches;
use serde_json::json;

use crate::client::Client;
use crate::error::{CliError, EXIT_AUTH, EXIT_NETWORK};
use crate::output::{Output, redact};
use crate::request::ApiRequest;
use crate::token::{self, Source, TOKEN_ENV};

/// What a token may do, as the server sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Read and write.
    Write,
    /// Read only (writes get 403).
    Read,
    /// No token was sent; the server is reachable.
    None,
}

impl Access {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::None => "none",
        }
    }
}

/// The auth probe: the first write tool with a JSON body, sent with an
/// empty body. The server checks the token first (401 / 403), then refuses
/// the empty input (400) before it touches any data, so the probe changes
/// nothing. There is no "who am I" route yet (follow-up in docs/TASKS.md).
fn probe_request() -> Result<ApiRequest, CliError> {
    let tool = TOOLS
        .iter()
        .find(|t| t.scope == Scope::Write && matches!(t.rest.input, RestInput::JsonBody))
        .ok_or_else(|| CliError::local("internal_error", "no write tool to probe with"))?;
    let path = tool
        .rest
        .path_params
        .iter()
        .fold(tool.rest.path.to_owned(), |p, param| {
            p.replace(&format!("{{{}}}", param.name), "0")
        });
    Ok(ApiRequest {
        method: tool.rest.method,
        path,
        query: Vec::new(),
        body: Some(json!({})),
        write: true,
        zip: false,
    })
}

/// What `token` may do on the server.
///
/// # Errors
/// `invalid_token` (exit 3) for a refused token; network errors (exit 7).
pub fn probe(client: &Client, token: Option<&str>) -> Result<Access, CliError> {
    match client.call(&probe_request()?, token) {
        // A write that passed auth with an empty body cannot succeed;
        // a success would mean the server accepted it, so treat it as write.
        Ok(_) => Ok(Access::Write),
        Err(e) if e.status == Some(400) => Ok(Access::Write),
        Err(e) if e.status == Some(403) && e.code == "insufficient_scope" => Ok(Access::Read),
        Err(e) if e.status == Some(401) && token.is_none() => Ok(Access::None),
        Err(e) => Err(e),
    }
}

/// `bookmarks login`.
///
/// # Errors
/// Usage (no token given without a terminal), auth, network, keychain.
pub fn login(client: &Client, m: &ArgMatches, out: Output) -> Result<(), CliError> {
    let server = client.server();
    let token = match (m.get_one::<String>("token"), m.get_flag("with-token")) {
        (Some(t), _) => t.trim().to_owned(),
        (None, true) => read_stdin_token()?,
        (None, false) if std::io::stdin().is_terminal() => {
            rpassword::prompt_password(format!(
                "Paste a personal access token for {server} (from {server}/admin/tokens; input hidden): "
            ))
            .map_err(|e| CliError::local("tty_error", format!("cannot read the terminal: {e}")))?
            .trim()
            .to_owned()
        }
        (None, false) => {
            return Err(CliError::usage("No token given, and stdin is not a terminal").hint(
                "bookmarks login --with-token < token.txt, or set BOOKMARKS_TOKEN (no login needed)",
            ));
        }
    };
    token::check_shape(&token)?;
    let access = if m.get_flag("no-verify") {
        None
    } else {
        Some(probe(client, Some(&token))?)
    };
    token::store(server, &token)?;
    if token::from_env().is_some() {
        out.note(&format!(
            "note: {TOKEN_ENV} is set; it wins over the stored token until you unset it"
        ));
    }
    let scope = access.map(Access::as_str);
    let human = format!(
        "Logged in to {server} with {}{}. The token is in the OS keychain.{}",
        redact(&token),
        scope.map(|s| format!(" (scope {s})")).unwrap_or_default(),
        if access == Some(Access::Read) {
            "\nThis token is read-only: save, update, delete and categories create/update will fail."
        } else {
            ""
        }
    );
    out.value(
        &json!({ "server": server, "stored": true, "scope": scope, "token": redact(&token) }),
        &human,
    );
    Ok(())
}

fn read_stdin_token() -> Result<String, CliError> {
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| CliError::local("stdin_error", format!("cannot read stdin: {e}")))?;
    Ok(line.trim().to_owned())
}

/// `bookmarks logout`: idempotent.
///
/// # Errors
/// `keychain_error`.
pub fn logout(client: &Client, out: Output) -> Result<(), CliError> {
    let server = client.server();
    let removed = token::remove(server)?;
    let mut human = if removed {
        format!("Logged out of {server}: the token was removed from the OS keychain.")
    } else {
        format!("No stored token for {server}; nothing to do.")
    };
    if token::from_env().is_some() {
        human.push_str(&format!("\n{TOKEN_ENV} is still set in this shell."));
    }
    out.value(&json!({ "server": server, "removed": removed }), &human);
    Ok(())
}

/// `bookmarks status` (alias `whoami`).
///
/// # Errors
/// Exit 3 when the token is refused, 7 when the server cannot be reached;
/// the status is printed first either way.
pub fn status(client: &Client, out: Output) -> Result<(), CliError> {
    let server = client.server();
    let token = token::resolve(server);
    let probe = probe(client, token.as_ref().map(|t| t.value.as_str()));
    let (auth, err) = match &probe {
        Ok(access) => (access.as_str(), None),
        Err(e) if e.exit == EXIT_AUTH => ("invalid", Some(e.clone())),
        Err(e) if e.exit == EXIT_NETWORK => ("unknown", Some(e.clone())),
        Err(e) => ("unknown", Some(e.clone())),
    };
    let value = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "server": server,
        "reachable": !matches!(&err, Some(e) if e.exit == EXIT_NETWORK),
        "token": token.as_ref().map(|t| json!({ "source": t.source.as_str(), "token": redact(&t.value) })),
        "auth": auth,
    });
    let source = match &token {
        Some(t) if t.source == Source::Env => format!("{} (from {TOKEN_ENV})", redact(&t.value)),
        Some(t) => format!("{} (from the OS keychain)", redact(&t.value)),
        None => "none (reads work; writes need: bookmarks login)".to_owned(),
    };
    let human = format!(
        "bookmarks-cli {}\nserver: {server}\ntoken:  {source}\nauth:   {auth}",
        env!("CARGO_PKG_VERSION")
    );
    out.value(&value, &human);
    err.map_or(Ok(()), Err)
}

/// For tests: the probe as JSON.
#[cfg(test)]
pub fn probe_json() -> serde_json::Value {
    let req = probe_request().unwrap();
    json!({ "method": req.method.as_str(), "path": req.path, "body": req.body })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_probe_is_a_write_with_an_empty_body() {
        let probe = super::probe_json();
        assert_eq!(probe["body"], serde_json::json!({}));
        assert_ne!(probe["method"], "GET");
        assert!(probe["path"].as_str().unwrap().starts_with("/api/v1/"));
    }
}

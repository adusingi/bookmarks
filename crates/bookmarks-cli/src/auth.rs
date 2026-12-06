//! `login`, `logout` and `status`: the commands that are not registry tools.

use std::io::{BufRead, IsTerminal};

use bookmarks_tools::{EXTRA_ROUTES, Method};
use clap::ArgMatches;
use serde_json::{Value, json};

use crate::client::Client;
use crate::error::{CliError, EXIT_AUTH, EXIT_NETWORK};
use crate::output::{Output, redact};
use crate::request::ApiRequest;
use crate::token::{self, Source, TOKEN_ENV};

/// `operationId` of the auth introspection route (`GET /api/v1/token`).
const TOKEN_INFO: &str = "get_token_info";

/// `GET /api/v1/token`: what the credential is and may do. It reads
/// nothing else and changes nothing.
fn token_request() -> Result<ApiRequest, CliError> {
    let route = EXTRA_ROUTES
        .iter()
        .find(|r| r.operation_id == TOKEN_INFO)
        .ok_or_else(|| CliError::local("internal_error", "no token route in the registry"))?;
    Ok(ApiRequest {
        method: Method::Get,
        path: route.path.to_owned(),
        query: Vec::new(),
        body: None,
        write: true,
        zip: false,
    })
}

/// The server's description of `token` (`{kind, scope, name?,
/// expires_at?, resource?}`), or `None` when no token was sent and the
/// server answered 401 (it is reachable; reads need no token).
///
/// # Errors
/// `invalid_token` (exit 3) for a refused token; network errors (exit 7).
pub fn introspect(client: &Client, token: Option<&str>) -> Result<Option<Value>, CliError> {
    match client.call(&token_request()?, token) {
        Ok(raw) => serde_json::from_str(raw.get())
            .map(Some)
            .map_err(|e| CliError::network(format!("bad /api/v1/token answer: {e}"))),
        Err(e) if e.status == Some(401) && token.is_none() => Ok(None),
        Err(e) if e.status == Some(404) => Err(CliError::network(
            "This server has no /api/v1/token route (an older Bookmarks)",
        )
        .hint("update the server, or check --server")),
        Err(e) => Err(e),
    }
}

/// `scope write, expires 2027-01-05T01:02:03.456Z` (or `never expires`).
fn describe(info: &Value) -> String {
    let scope = info["scope"].as_str().unwrap_or("unknown");
    let expiry = info["expires_at"]
        .as_str()
        .map_or_else(|| "never expires".to_owned(), |t| format!("expires {t}"));
    let name = info["name"]
        .as_str()
        .map(|n| format!(", name {n:?}"))
        .unwrap_or_default();
    format!("scope {scope}, {expiry}{name}")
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
    let info = if m.get_flag("no-verify") {
        None
    } else {
        introspect(client, Some(&token))?
    };
    token::store(server, &token)?;
    if token::from_env().is_some() {
        out.note(&format!(
            "note: {TOKEN_ENV} is set; it wins over the stored token until you unset it"
        ));
    }
    let read_only = info.as_ref().is_some_and(|i| i["scope"] == "read");
    let human = format!(
        "Logged in to {server} with {}{}. The token is in the OS keychain.{}",
        redact(&token),
        info.as_ref()
            .map(|i| format!(" ({})", describe(i)))
            .unwrap_or_default(),
        if read_only {
            "\nThis token is read-only: save, update, delete and categories create/update will fail."
        } else {
            ""
        }
    );
    out.value(
        &json!({ "server": server, "stored": true, "token": redact(&token), "info": info }),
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
    let result = introspect(client, token.as_ref().map(|t| t.value.as_str()));
    let (auth, info, err) = match result {
        Ok(Some(info)) => (
            info["scope"].as_str().unwrap_or("unknown").to_owned(),
            Some(info),
            None,
        ),
        Ok(None) => ("none".to_owned(), None, None),
        Err(e) if e.exit == EXIT_AUTH => ("invalid".to_owned(), None, Some(e)),
        Err(e) => ("unknown".to_owned(), None, Some(e)),
    };
    let value = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "server": server,
        "reachable": !matches!(&err, Some(e) if e.exit == EXIT_NETWORK),
        "token": token.as_ref().map(|t| json!({ "source": t.source.as_str(), "token": redact(&t.value) })),
        "auth": auth,
        "info": info,
    });
    let source = match &token {
        Some(t) if t.source == Source::Env => format!("{} (from {TOKEN_ENV})", redact(&t.value)),
        Some(t) => format!("{} (from the OS keychain)", redact(&t.value)),
        None => "none (reads work; writes need: bookmarks login)".to_owned(),
    };
    let detail = info.as_ref().map_or_else(|| auth.clone(), describe);
    let human = format!(
        "bookmarks-cli {}\nserver: {server}\ntoken:  {source}\nauth:   {detail}",
        env!("CARGO_PKG_VERSION")
    );
    out.value(&value, &human);
    err.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn the_token_route_is_a_get_without_a_body() {
        let req = super::token_request().unwrap();
        assert_eq!(
            (req.method.as_str(), req.path.as_str(), req.body.is_none()),
            ("GET", "/api/v1/token", true)
        );
    }

    #[test]
    fn descriptions_name_scope_and_expiry() {
        let info = json!({"kind": "personal", "scope": "read", "name": "cli",
                          "expires_at": "2027-01-05T01:02:03.456Z"});
        assert_eq!(
            super::describe(&info),
            "scope read, expires 2027-01-05T01:02:03.456Z, name \"cli\""
        );
        assert_eq!(
            super::describe(&json!({"kind": "session", "scope": "write"})),
            "scope write, never expires"
        );
    }
}

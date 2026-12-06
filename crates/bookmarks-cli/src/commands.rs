//! Running a tool command: arguments → request → call (or `--dry-run`) →
//! output. `save` adds many URLs and stdin, `delete` the confirmation and
//! `export okf` the files.

use std::io::{BufRead, IsTerminal, Write};

use bookmarks_tools::ToolDef;
use clap::ArgMatches;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::args::{Field, Loc, fields, urls, values};
use crate::client::Client;
use crate::error::{CliError, EXIT_LOCAL};
use crate::export;
use crate::output::Output;
use crate::request::{ApiRequest, build};
use crate::spec::{Kind, spec_for};
use crate::token;

/// Run the command of `tool`.
///
/// # Errors
/// The first failure; a batch save goes on after errors that do not stop it.
pub fn run(tool: &ToolDef, m: &ArgMatches, client: &Client, out: Output) -> Result<(), CliError> {
    let spec = spec_for(tool);
    let fields = fields(tool);
    let given = values(&spec, &fields, m)?;
    let dry_run = m.get_flag("dry-run");
    match spec.kind {
        Kind::Save => save(tool, &fields, given, m, client, out, dry_run),
        Kind::Delete => {
            let req = build(tool, &given)?;
            if !dry_run && !m.get_flag("yes") {
                confirm(&format!("{} ({})?", tool.title, req.path))?;
            }
            send(&req, client, out, dry_run)
        }
        Kind::Export => {
            let req = build(tool, &given)?;
            if let Some(data) = execute(&req, client, out, dry_run)? {
                let dir = m.get_one::<String>("dir").map_or("-", String::as_str);
                export::write(&data, dir, m.get_flag("force"), out)?;
            }
            Ok(())
        }
        Kind::Call => send(&build(tool, &given)?, client, out, dry_run),
    }
}

/// Send and print the result.
fn send(req: &ApiRequest, client: &Client, out: Output, dry_run: bool) -> Result<(), CliError> {
    if let Some(data) = execute(req, client, out, dry_run)? {
        out.data(&data);
    }
    Ok(())
}

/// The call's `data`, or `None` after printing a dry run.
fn execute(
    req: &ApiRequest,
    client: &Client,
    out: Output,
    dry_run: bool,
) -> Result<Option<Box<RawValue>>, CliError> {
    let token = if req.write {
        token::resolve(client.server())
    } else {
        None
    };
    let token = token.map(|t| t.value);
    if dry_run {
        out.dry_run(req, client.server(), token.as_deref());
        return Ok(None);
    }
    if req.write && token.is_none() {
        return Err(CliError::no_token(client.server()));
    }
    client.call(req, token.as_deref()).map(Some)
}

fn save(
    tool: &ToolDef,
    fields: &[Field],
    given: Vec<(Field, Value)>,
    m: &ArgMatches,
    client: &Client,
    out: Output,
    dry_run: bool,
) -> Result<(), CliError> {
    let mut list = urls(m);
    if list.is_empty() || list == ["-"] {
        list = stdin_urls()?;
    }
    if list.len() > 1 && given.iter().any(|(f, _)| f.loc == Loc::Body) {
        return Err(CliError::usage(
            "--title, --description and --category apply to one URL; save several URLs without them",
        )
        .hint("bookmarks save <url> --title \"…\", once per URL"));
    }
    let url_field = fields
        .iter()
        .find(|f| f.name == "url")
        .cloned()
        .ok_or_else(|| CliError::local("internal_error", "save_bookmark has no url field"))?;
    let mut first_error: Option<CliError> = None;
    for (n, url) in list.iter().enumerate() {
        let mut input = given.clone();
        input.push((url_field.clone(), Value::String(url.clone())));
        let result = build(tool, &input).and_then(|req| send(&req, client, out, dry_run));
        if let Err(err) = result {
            if list.len() == 1 {
                return Err(err);
            }
            let err = err.for_url(url);
            let stop = err.stops_batch();
            if stop {
                let left = list.len() - n - 1;
                let err = CliError {
                    message: format!("{} ({left} URLs not tried)", err.message),
                    ..err
                };
                out.error(&err);
                return Err(first_error.unwrap_or(err));
            }
            out.error(&err);
            first_error.get_or_insert(err);
        }
    }
    first_error.map_or(Ok(()), Err)
}

/// URLs from stdin, one per line; blank lines and `#` comments skipped.
fn stdin_urls() -> Result<Vec<String>, CliError> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err(CliError::usage("No URL given").hint(
            "bookmarks save https://example.com/, or pipe URLs: cat urls.txt | bookmarks save",
        ));
    }
    let mut urls = Vec::new();
    for line in stdin.lock().lines() {
        let line =
            line.map_err(|e| CliError::local("stdin_error", format!("cannot read stdin: {e}")))?;
        let line = line.trim();
        if !line.is_empty() && !line.starts_with('#') {
            urls.push(line.to_owned());
        }
    }
    if urls.is_empty() {
        return Err(CliError::usage("stdin had no URLs").hint("one URL per line"));
    }
    Ok(urls)
}

/// Ask on a terminal; without one, fail and ask for `--yes`.
fn confirm(question: &str) -> Result<(), CliError> {
    if !std::io::stdin().is_terminal() {
        return Err(
            CliError::usage("Deleting needs --yes when stdin is not a terminal")
                .hint("add --yes (check first with: bookmarks get <id>)"),
        );
    }
    let mut err = std::io::stderr();
    let _ = write!(err, "{question} This cannot be undone. [y/N] ");
    let _ = err.flush();
    let mut answer = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut answer)
        .map_err(|e| CliError::local("stdin_error", format!("cannot read stdin: {e}")))?;
    if matches!(answer.trim(), "y" | "Y" | "yes") {
        Ok(())
    } else {
        Err(CliError::new(
            EXIT_LOCAL,
            "cancelled",
            "Nothing was deleted",
        ))
    }
}

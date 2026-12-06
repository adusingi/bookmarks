//! The `bookmarks` CLI as a library (the binary is `src/main.rs`): save, search, list and export your Bookmarks from a
//! terminal or an agent.
//!
//! A view of the tool registry (`bookmarks-tools`, map decision D7): every
//! registry tool is a command, built at run time from the tool's REST
//! binding and input schema, and calls the same `/api/v1` route. See
//! README.md.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod args;
mod auth;
pub mod cli;
pub mod client;
mod commands;
pub mod error;
mod export;
pub mod help;
pub mod output;
mod render;
pub mod request;
pub mod server;
pub mod spec;
pub mod token;

use clap::error::ErrorKind;

use crate::client::Client;
use crate::error::{CliError, EXIT_OK, EXIT_USAGE};
use crate::output::Output;

/// Run the CLI on the process arguments; returns the exit code.
#[must_use]
pub fn main_entry() -> u8 {
    let json = std::env::args().any(|a| a == "--json");
    let matches = match cli::command().try_get_matches() {
        Ok(m) => m,
        Err(e) => return clap_error(&e, json),
    };
    let out = Output::detect(matches.get_flag("json"));
    match run(&matches, out) {
        Ok(()) => EXIT_OK,
        Err(err) => {
            out.error(&err);
            err.exit
        }
    }
}

fn run(matches: &clap::ArgMatches, out: Output) -> Result<(), CliError> {
    let raw = matches
        .get_one::<String>("server")
        .map_or(server::DEFAULT_SERVER, String::as_str);
    let client = Client::new(&server::normalize(raw)?)?;
    let (words, leaf) = cli::leaf(matches);
    match words
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["login"] => auth::login(&client, leaf, out),
        ["logout"] => auth::logout(&client, out),
        ["status"] => auth::status(&client, out),
        _ => match cli::tool_for(&words) {
            Some(tool) => commands::run(tool, leaf, &client, out),
            None => Err(
                CliError::usage(format!("Unknown command: {}", words.join(" ")))
                    .hint("see bookmarks --help"),
            ),
        },
    }
}

/// Help and version go to stdout with exit 0; usage errors to stderr with
/// exit 2 (as JSON with `--json`).
fn clap_error(e: &clap::Error, json: bool) -> u8 {
    if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
        let _ = e.print();
        return EXIT_OK;
    }
    if e.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
        let _ = e.print();
        return EXIT_USAGE;
    }
    if json {
        let detail = e.to_string();
        let first = detail
            .lines()
            .next()
            .unwrap_or("usage error")
            .trim_start_matches("error: ");
        let err = CliError::usage(first)
            .hint("see bookmarks --help, or bookmarks <command> --help for examples");
        Output::detect(true).error(&err);
    } else {
        let _ = e.print();
    }
    EXIT_USAGE
}

/// The requests that the tool command in `argv` would send, without
/// sending them or reading stdin (tests; `--dry-run` shows the same).
///
/// # Errors
/// `usage_error` for a bad command line or a command that is not a tool.
pub fn plan(argv: &[&str]) -> Result<Vec<request::ApiRequest>, CliError> {
    let matches = cli::command()
        .try_get_matches_from(argv)
        .map_err(|e| CliError::usage(e.to_string()))?;
    let (words, leaf) = cli::leaf(&matches);
    let tool = cli::tool_for(&words)
        .ok_or_else(|| CliError::usage(format!("not a tool command: {}", words.join(" "))))?;
    let spec = spec::spec_for(tool);
    let fields = args::fields(tool);
    let given = args::values(&spec, &fields, leaf)?;
    if spec.kind != spec::Kind::Save {
        return Ok(vec![request::build(tool, &given)?]);
    }
    let url = fields.iter().find(|f| f.name == "url");
    args::urls(leaf)
        .into_iter()
        .map(|u| {
            let mut input = given.clone();
            if let Some(field) = url {
                input.push((field.clone(), serde_json::Value::String(u)));
            }
            request::build(tool, &input)
        })
        .collect()
}

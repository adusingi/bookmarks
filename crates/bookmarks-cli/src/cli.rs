//! The command tree: global flags, the auth commands, and one command per
//! registry tool (built at run time from `bookmarks_tools::TOOLS`).

use bookmarks_tools::{Scope, TOOLS, ToolDef};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde_json::Value;

use crate::args::{clap_args, fields, is_positional};
use crate::help;
use crate::server::DEFAULT_SERVER;
use crate::spec::{CommandSpec, Kind, arg_name, spec_for, words};

/// Commands that are not registry tools.
pub const AUTH_COMMANDS: [&str; 3] = ["login", "logout", "status"];

/// About lines of command groups (`bookmarks categories`, `bookmarks export`).
const GROUPS: [(&str, &str); 2] = [
    ("categories", "List, create and rename categories"),
    ("export", "Export every bookmark"),
];

/// The whole command tree.
pub fn command() -> Command {
    let mut root = Command::new("bookmarks")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Save, search, list and export your Bookmarks from a terminal or an agent.")
        .after_help(help::MAIN)
        .subcommand_required(true)
        .arg_required_else_help(true)
        .arg(
            Arg::new("json")
                .long("json")
                .global(true)
                .display_order(900)
                .action(ArgAction::SetTrue)
                .help("Print JSON: the REST `data` on stdout, errors as {\"error\": …} on stderr"),
        )
        .arg(
            Arg::new("server")
                .long("server")
                .global(true)
                .display_order(901)
                .env("BOOKMARKS_SERVER")
                .default_value(DEFAULT_SERVER)
                .value_name("URL")
                .help("The Bookmarks site (self-hosters: your own Worker)"),
        )
        .subcommand(
            Command::new("login")
                .about("Store a personal access token in the OS keychain")
                .after_help(help::LOGIN)
                .arg(
                    Arg::new("with-token")
                        .long("with-token")
                        .action(ArgAction::SetTrue)
                        .conflicts_with("token")
                        .help("Read the token from stdin (first line)"),
                )
                .arg(
                    Arg::new("token").long("token").value_name("TOKEN").help(
                        "The token itself (visible in the process list; prefer --with-token)",
                    ),
                )
                .arg(
                    Arg::new("no-verify")
                        .long("no-verify")
                        .action(ArgAction::SetTrue)
                        .help("Store the token without asking the server"),
                ),
        )
        .subcommand(
            Command::new("logout")
                .about("Remove the stored token for the server")
                .after_help(help::LOGOUT),
        )
        .subcommand(
            Command::new("status")
                .visible_alias("whoami")
                .about("Show the server, the token and what it may do")
                .after_help(help::STATUS),
        );
    for tool in &TOOLS {
        let spec = spec_for(tool);
        let words = words(&spec);
        root = insert(root, &words, tool_command(tool, &spec, &words));
    }
    root
}

/// Add `leaf` under the group commands `words[..len-1]`, making them as needed.
fn insert(parent: Command, words: &[String], leaf: Command) -> Command {
    let [first, rest @ ..] = words else {
        return parent;
    };
    if rest.is_empty() {
        return parent.subcommand(leaf);
    }
    let parent = if parent.find_subcommand(first).is_some() {
        parent
    } else {
        let about = GROUPS
            .iter()
            .find(|(g, _)| g == first)
            .map_or_else(|| format!("{first} commands"), |(_, a)| (*a).to_owned());
        parent.subcommand(
            Command::new(first.clone())
                .about(about)
                .subcommand_required(true)
                .arg_required_else_help(true),
        )
    };
    parent.mut_subcommand(first.clone(), |group| insert(group, rest, leaf))
}

fn tool_command(tool: &ToolDef, spec: &CommandSpec, words: &[String]) -> Command {
    let fields = fields(tool);
    let mut after = String::new();
    if tool.scope == Scope::Write {
        after.push_str(help::WRITE_NOTE);
        after.push_str("\n\n");
    }
    after.push_str("Examples:\n");
    let examples: Vec<String> = if spec.examples.is_empty() {
        vec![generated_example(tool, spec, words)]
    } else {
        spec.examples.iter().map(|e| (*e).to_owned()).collect()
    };
    for example in examples {
        after.push_str("  ");
        after.push_str(&example);
        after.push('\n');
    }
    let name = words.last().cloned().unwrap_or_default();
    let mut cmd = Command::new(name)
        .about(tool.title)
        .long_about(tool.description)
        .after_help(after.trim_end().to_owned())
        .args(clap_args(spec, &fields))
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .display_order(800)
                .action(ArgAction::SetTrue)
                .help("Print the request instead of sending it"),
        );
    match spec.kind {
        Kind::Delete => {
            cmd = cmd.arg(
                Arg::new("yes")
                    .long("yes")
                    .short('y')
                    .action(ArgAction::SetTrue)
                    .help("Do not ask (needed when stdin is not a terminal)"),
            );
        }
        Kind::Export => {
            cmd =
                cmd.arg(Arg::new("dir").value_name("DIR").required(true).help(
                    "Directory for the bundle (made if missing); `-` prints the bundle JSON",
                ))
                .arg(
                    Arg::new("force")
                        .long("force")
                        .action(ArgAction::SetTrue)
                        .help(
                            "Write into a non-empty directory (same-named files are overwritten)",
                        ),
                );
        }
        Kind::Call | Kind::Save => {}
    }
    cmd
}

/// An example from the tool's example input, for a tool without a spec.
fn generated_example(tool: &ToolDef, spec: &CommandSpec, words: &[String]) -> String {
    let input = tool.example_input();
    let mut out = format!("bookmarks {}", words.join(" "));
    let text = |v: &Value| match v {
        Value::String(s) if s.contains(' ') => format!("{s:?}"),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let fields = fields(tool);
    for field in fields.iter().filter(|f| is_positional(spec, f)) {
        if let Some(v) = input.get(&field.name) {
            out.push(' ');
            out.push_str(&text(v));
        }
    }
    for field in fields.iter().filter(|f| !is_positional(spec, f)) {
        if let Some(v) = input.get(&field.name) {
            out.push_str(&format!(" --{} {}", arg_name(spec, &field.name), text(v)));
        }
    }
    out
}

/// The command words of the chosen leaf, and its matches.
pub fn leaf(m: &ArgMatches) -> (Vec<String>, &ArgMatches) {
    let mut words = Vec::new();
    let mut cur = m;
    while let Some((name, sub)) = cur.subcommand() {
        words.push(name.to_owned());
        cur = sub;
    }
    (words, cur)
}

/// The tool whose command is `words`.
pub fn tool_for(words: &[String]) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|t| self::words(&spec_for(t)) == words)
}

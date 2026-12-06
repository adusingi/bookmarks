//! No drift (map decision D7): every registry tool is a CLI command and
//! every command is a registry tool (except login, logout and status);
//! every input field is reachable; every help example parses.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use bookmarks_cli::args::fields;
use bookmarks_cli::cli::{AUTH_COMMANDS, command};
use bookmarks_cli::help;
use bookmarks_cli::spec::{COMMANDS, spec_for, words};
use bookmarks_tools::{Scope, TOOLS};
use clap::Command;

/// Every leaf command as its words (without the built-in `help`).
fn leaves(cmd: &Command, prefix: &[String], out: &mut Vec<Vec<String>>) {
    for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
        let mut path = prefix.to_vec();
        path.push(sub.get_name().to_owned());
        if sub.has_subcommands() {
            leaves(sub, &path, out);
        } else {
            out.push(path);
        }
    }
}

fn find<'a>(cmd: &'a Command, words: &[String]) -> &'a Command {
    words.iter().fold(cmd, |c, w| c.find_subcommand(w).unwrap())
}

#[test]
fn the_command_tree_is_valid() {
    command().debug_assert();
}

#[test]
fn every_tool_has_a_spec_in_registry_order() {
    let tools: Vec<&str> = TOOLS.iter().map(|t| t.name).collect();
    let specs: Vec<&str> = COMMANDS.iter().map(|c| c.tool).collect();
    assert_eq!(specs, tools);
}

#[test]
fn every_tool_is_a_command_and_every_command_a_tool() {
    let mut got = Vec::new();
    leaves(&command(), &[], &mut got);
    let mut want: Vec<Vec<String>> = TOOLS.iter().map(|t| words(&spec_for(t))).collect();
    want.extend(AUTH_COMMANDS.iter().map(|c| vec![(*c).to_owned()]));
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn every_input_field_is_an_argument() {
    let root = command();
    for tool in &TOOLS {
        let cmd = find(&root, &words(&spec_for(tool)));
        let ids: Vec<&str> = cmd.get_arguments().map(|a| a.get_id().as_str()).collect();
        for field in fields(tool) {
            assert!(
                ids.contains(&field.name.as_str()),
                "{}: {}",
                tool.name,
                field.name
            );
        }
        let input = tool.example_input();
        let mut example: Vec<&str> = input
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        example.retain(|k| !ids.contains(k) && *k != "slug");
        assert!(
            example.is_empty(),
            "{}: example fields {example:?} have no argument",
            tool.name
        );
    }
}

#[test]
fn help_says_what_needs_a_token_and_has_examples() {
    let root = command();
    for tool in &TOOLS {
        let mut cmd = find(&root, &words(&spec_for(tool))).clone();
        let text = cmd.render_long_help().to_string();
        assert!(text.contains("Examples:\n  bookmarks "), "{}", tool.name);
        assert_eq!(
            text.contains("Needs a personal access token"),
            tool.scope == Scope::Write,
            "{}",
            tool.name
        );
    }
    for name in AUTH_COMMANDS {
        let mut cmd = root.find_subcommand(name).unwrap().clone();
        assert!(
            cmd.render_long_help().to_string().contains("Examples:"),
            "{name}"
        );
    }
}

/// Split a shell line into words (double quotes only, as the examples use).
fn shell_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ' ' if !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The `bookmarks …` command of an example line: after a pipe, before a
/// redirect and before a `(comment)`.
fn invocation(line: &str) -> Option<Vec<String>> {
    let start = line.find("bookmarks ")?;
    let cmd = &line[start..];
    let cmd = cmd.split(['<', '>', '(']).next()?.trim();
    Some(shell_words(cmd))
}

fn examples() -> Vec<String> {
    let mut lines: Vec<String> = COMMANDS
        .iter()
        .flat_map(|c| c.examples.iter().map(|e| (*e).to_owned()))
        .collect();
    for text in [help::MAIN, help::LOGIN, help::LOGOUT, help::STATUS] {
        let block = text.split("Examples:\n").nth(1).unwrap();
        lines.extend(
            block
                .lines()
                .take_while(|l| l.starts_with("  "))
                .map(str::to_owned),
        );
    }
    lines
}

#[test]
fn every_example_parses() {
    let mut n = 0;
    for line in examples() {
        let Some(argv) = invocation(&line) else {
            panic!("no bookmarks command in {line:?}");
        };
        if argv.len() < 2 {
            continue;
        }
        if let Err(e) = command().try_get_matches_from(&argv) {
            panic!("{line:?} does not parse: {e}");
        }
        n += 1;
    }
    assert!(n >= 30, "only {n} examples checked");
}

//! `pg-to-d1 <dump.sql|export.json> [--out import.sql] [--report report.md]`
//!
//! Reads a `pg_dump --data-only` (plain) or a JSON export of the Bookmarks
//! Postgres database, writes the D1 import SQL and prints the import report.
//! See `scripts/pg-to-d1/README.md`.

use std::process::ExitCode;

use bookmarks_pg_to_d1::{Finding, parse, report, to_sql};

const USAGE: &str = "usage: pg-to-d1 <dump.sql|export.json> [--out import.sql] [--report report.md]

Reads pg_dump --data-only (plain format) or a JSON export; writes D1 SQL
(default: stdout) and the import report (default: stderr).
Example:
  pg_dump --data-only --table=categories --table=resources \"$DATABASE_URL\" > dump.sql
  cargo run -p bookmarks-pg-to-d1 -- dump.sql --out import.sql --report import-report.md
  npx wrangler d1 execute bookmarks --remote --file import.sql";

struct Args {
    input: String,
    out: Option<String>,
    report: Option<String>,
}

fn args() -> Result<Args, String> {
    let mut input = None;
    let mut out = None;
    let mut report = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" => out = Some(it.next().ok_or("--out needs a path")?),
            "--report" => report = Some(it.next().ok_or("--report needs a path")?),
            "-h" | "--help" => return Err(String::new()),
            _ if input.is_none() && !arg.starts_with('-') => input = Some(arg),
            _ => return Err(format!("unexpected argument {arg:?}")),
        }
    }
    Ok(Args {
        input: input.ok_or("missing input file")?,
        out,
        report,
    })
}

fn render(findings: &[Finding], categories: usize, resources: usize) -> String {
    let mut text = format!(
        "# Import report\n\n{categories} categories and {resources} bookmarks imported unchanged.\n\n"
    );
    if findings.is_empty() {
        text.push_str("Every row passes today's rules.\n");
        return text;
    }
    text.push_str("Rows that break today's rules (imported as they are):\n\n| Table | Id | Code | Note |\n|---|---|---|---|\n");
    for f in findings {
        text.push_str(&format!(
            "| {} | {} | `{}` | {} |\n",
            f.table,
            f.id,
            f.code,
            f.message.replace('|', "\\|")
        ));
    }
    text
}

fn run() -> Result<(), String> {
    let args = args()?;
    let text = std::fs::read_to_string(&args.input).map_err(|e| format!("{}: {e}", args.input))?;
    let data = parse(&text).map_err(|e| e.to_string())?;
    let sql = to_sql(&data).map_err(|e| e.to_string())?;
    let findings = report(&data);
    let report_text = render(&findings, data.categories.len(), data.resources.len());
    match &args.out {
        Some(path) => std::fs::write(path, sql).map_err(|e| format!("{path}: {e}"))?,
        None => print!("{sql}"),
    }
    match &args.report {
        Some(path) => std::fs::write(path, &report_text).map_err(|e| format!("{path}: {e}"))?,
        None => eprint!("{report_text}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pg-to-d1: {e}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}

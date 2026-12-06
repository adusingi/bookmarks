//! End to end against a running Worker: every command, its exit code and
//! its JSON, and `export okf` against the Worker's own zip.
//!
//! Ignored by default. `scripts/cli-e2e.sh` starts `wrangler dev` on a
//! fresh local D1, makes a write token and runs this test with
//! `BOOKMARKS_TEST_SERVER` and `BOOKMARKS_TOKEN` set.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use serde_json::Value;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Run {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|e| panic!("not JSON ({e}): {}", self.stdout))
    }
}

fn server() -> String {
    std::env::var("BOOKMARKS_TEST_SERVER")
        .expect("set BOOKMARKS_TEST_SERVER (see scripts/cli-e2e.sh)")
}

fn run_with(args: &[&str], stdin: &str, token: Option<&str>) -> Run {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_bookmarks"));
    cmd.args(args)
        .env("BOOKMARKS_SERVER", server())
        .env_remove("BOOKMARKS_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(token) = token {
        cmd.env("BOOKMARKS_TOKEN", token);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let run = Run {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    };
    eprintln!("$ bookmarks {} → {}", args.join(" "), run.code);
    run
}

fn token() -> String {
    std::env::var("BOOKMARKS_TOKEN").expect("set BOOKMARKS_TOKEN to a write token")
}

fn ok(args: &[&str]) -> Value {
    let r = run_with(args, "", Some(&token()));
    assert_eq!(r.code, 0, "{args:?}: {}", r.stderr);
    r.json()
}

fn fails(args: &[&str], token: Option<&str>, exit: i32, code: &str) {
    let r = run_with(args, "", token);
    assert_eq!(r.code, exit, "{args:?}: {}", r.stderr);
    let err: Value = serde_json::from_str(r.stderr.trim()).unwrap();
    assert_eq!(err["error"]["code"], code, "{args:?}");
}

#[test]
#[ignore = "needs a running Worker: scripts/cli-e2e.sh"]
fn every_command_against_the_worker() {
    let n = std::process::id();
    let slug = format!("cli-e2e-{n}");
    let status = ok(&["status", "--json"]);
    assert_eq!(status["auth"], "write");
    assert_eq!(status["info"]["kind"], "personal");
    assert_eq!(status["info"]["name"], "cli-e2e");
    assert!(status["info"].get("expires_at").is_none(), "{status}");
    let anonymous = run_with(&["status", "--json"], "", None);
    assert_eq!(anonymous.code, 0, "{}", anonymous.stderr);
    assert_eq!(anonymous.json()["auth"], "none");

    // categories
    let cat = ok(&["categories", "create", "CLI e2e", "--slug", &slug, "--json"]);
    let cat_id = cat["id"].to_string();
    let renamed = ok(&[
        "categories",
        "update",
        &cat_id,
        "--name",
        "CLI e2e 2",
        "--slug",
        &slug,
        "--json",
    ]);
    assert_eq!(renamed["name"], "CLI e2e 2");
    fails(
        &[
            "categories",
            "create",
            "Other name",
            "--slug",
            &slug,
            "--json",
        ],
        Some(&token()),
        5,
        "conflict",
    );
    let cats = ok(&["categories", "list", "--json"]);
    assert!(
        cats["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["slug"] == slug.as_str())
    );

    // save (no page fetch: title, description and category are given)
    let url = format!("https://example.com/cli-e2e-{n}");
    let args = [
        "save",
        &url,
        "--title",
        "Zebrafish CLI test",
        "--description",
        "d",
        "--category",
        &slug,
        "--json",
    ];
    let saved = ok(&args);
    assert_eq!(saved["created"], true);
    let id = saved["bookmark"]["id"].to_string();
    let bslug = saved["bookmark"]["slug"].as_str().unwrap().to_owned();
    assert_eq!(ok(&args)["created"], false, "saving twice is an update");

    // save: many URLs on stdin, JSON Lines out
    let stdin = format!(
        "https://example.com/cli-e2e-{n}-a\n# comment\n\nhttps://example.com/cli-e2e-{n}-b\n"
    );
    let r = run_with(
        &["save", "--category", &slug, "--json"],
        &stdin,
        Some(&token()),
    );
    assert_eq!(r.code, 2, "--category with several URLs is a usage error");
    let r = run_with(&["save", "--json"], &stdin, Some(&token()));
    assert_eq!(r.code, 0, "{}", r.stderr);
    let lines: Vec<Value> = r
        .stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    for line in &lines {
        ok(&[
            "delete",
            &line["bookmark"]["id"].to_string(),
            "--yes",
            "--json",
        ]);
    }

    // reads
    let page = ok(&["list", "--category", &slug, "--json"]);
    assert_eq!(page["total"], 1);
    let found = ok(&["search", "zebrafish", "--json"]);
    assert_eq!(found["bookmarks"][0]["url"], url.as_str());
    assert_eq!(ok(&["get", &id, "--json"])["slug"], bslug.as_str());
    assert_eq!(ok(&["get", &bslug, "--json"])["id"].to_string(), id);
    let human = run_with(&["list", "--category", &slug], "", None);
    assert!(
        human.stdout.starts_with("ID") && !human.stdout.contains('\x1b'),
        "{}",
        human.stdout
    );

    // update
    let up = ok(&[
        "update",
        &id,
        "--title",
        "Zebrafish 2",
        "--clear-description",
        "--json",
    ]);
    assert_eq!(
        (up["title"].as_str(), up["description"].is_null()),
        (Some("Zebrafish 2"), true)
    );
    fails(
        &["update", &id, "--category", "no-such-category", "--json"],
        Some(&token()),
        4,
        "category_not_found",
    );

    // export okf == the Worker's zip
    export_matches_zip();

    // auth failures and not found
    let bogus = format!("bkm_{}", "A".repeat(43));
    fails(
        &["delete", &id, "--yes", "--json"],
        Some(&bogus),
        3,
        "invalid_token",
    );
    fails(&["save", &url, "--json"], None, 3, "no_token");
    let bad = run_with(&["status", "--json"], "", Some(&bogus));
    assert_eq!(
        (bad.code, bad.json()["auth"].as_str()),
        (3, Some("invalid"))
    );
    ok(&["delete", &id, "--yes", "--json"]);
    fails(&["get", &id, "--json"], None, 4, "not_found");
    fails(
        &["delete", &id, "--yes", "--json"],
        Some(&token()),
        4,
        "not_found",
    );
}

/// `bookmarks export okf <dir>` writes exactly the files of the zip's
/// `knowledge/` folder (the export time aside: two exports, two times).
fn export_matches_zip() {
    let dir = std::env::temp_dir().join(format!("bookmarks-cli-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let summary = ok(&["export", "okf", dir.to_str().unwrap(), "--json"]);
    let cli_time = summary["generatedAt"].as_str().unwrap().to_owned();
    let mut cli = BTreeMap::new();
    for path in summary["files"].as_array().unwrap() {
        let path = path.as_str().unwrap();
        let text = std::fs::read_to_string(dir.join(path)).unwrap();
        cli.insert(path.to_owned(), text.replace(&cli_time, "<generatedAt>"));
    }
    let bytes = reqwest::blocking::get(format!("{}/api/v1/export/okf", server()))
        .unwrap()
        .bytes()
        .unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).unwrap();
    let mut files = BTreeMap::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().strip_prefix("knowledge/").unwrap().to_owned();
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        files.insert(name, text);
    }
    let log = files.get("log.md").unwrap();
    let zip_time = log
        .split("- ")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .to_owned();
    let zip: BTreeMap<String, String> = files
        .into_iter()
        .map(|(k, v)| (k, v.replace(&zip_time, "<generatedAt>")))
        .collect();
    assert!(cli.len() > 3, "{cli:?}");
    assert_eq!(cli, zip);
    std::fs::remove_dir_all(&dir).unwrap();
}

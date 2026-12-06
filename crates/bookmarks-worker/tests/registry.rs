//! `server.json` (repo root), the MCP Registry entry (ticket 09): valid
//! against the registry's JSON Schema, and naming this Worker's endpoint
//! and version.
//!
//! The schema is vendored at `scripts/registry/server.schema.json` so the
//! test runs offline; `scripts/registry/refresh-schema.sh` fetches the copy
//! named by `server.json`'s `$schema` again. The registry adds checks a
//! schema cannot express (namespace ownership, a reachable remote), which
//! `mcp-publisher publish` runs.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use bookmarks_tools::agents::{MCP_PATH, SERVICE_VERSION};
use bookmarks_worker::pages::agents;
use serde_json::{Value, json};

fn load(path: &str) -> Value {
    serde_json::from_str(&common::read(path)).unwrap()
}

fn errors(schema: &Value, doc: &Value) -> Vec<String> {
    let validator = jsonschema::validator_for(schema).unwrap();
    validator
        .iter_errors(doc)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect()
}

#[test]
fn server_json_is_valid_against_the_registry_schema() {
    let schema = load("scripts/registry/server.schema.json");
    let doc = load("server.json");
    assert_eq!(
        doc["$schema"], schema["$id"],
        "server.json names the vendored schema"
    );
    let errs = errors(&schema, &doc);
    assert!(errs.is_empty(), "server.json is invalid: {errs:#?}");

    // The validator does reject a bad entry.
    let bad = json!({ "name": "no-slash", "description": "", "version": "1" });
    assert!(errors(&schema, &bad).len() >= 2);
}

#[test]
fn server_json_matches_the_worker() {
    let doc = load("server.json");
    // DNS proof on mobayilo.com grants com.mobayilo/* (docs/RUNBOOK.md).
    assert_eq!(doc["name"], "com.mobayilo/bookmarks");
    assert_eq!(doc["version"], SERVICE_VERSION);
    let origin = "https://bookmarks.mobayilo.com";
    assert_eq!(
        doc["remotes"],
        json!([{ "type": "streamable-http", "url": format!("{origin}{MCP_PATH}") }])
    );
    assert_eq!(doc["websiteUrl"], format!("{origin}{}", agents::PATH));
    assert!(doc["description"].as_str().unwrap().chars().count() <= 100);
}

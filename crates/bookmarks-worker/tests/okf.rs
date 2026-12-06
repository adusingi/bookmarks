//! `GET /api/v1/export/okf` holds the same files as the retired `pnpm okf:export` of
//! the same rows (fixtures/okf-bundle.json).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{Cursor, Read};

use common::{TestHost, read};
use serde_json::Value;

#[test]
fn export_zip_matches_the_typescript_bundle() {
    let fixture: Value = serde_json::from_str(&read("fixtures/okf-bundle.json")).unwrap();
    let host = TestHost::with_fixture_data();
    // The fixture's generatedAt: 2026-12-06T01:02:03.456Z.
    host.now.set(1_796_518_923_456);
    let res = host.call("GET", "/api/v1/export/okf");
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("content-type"), Some("application/zip"));
    assert_eq!(
        res.header_value("content-disposition"),
        Some("attachment; filename=\"bookmarks-okf-2026-12-06.zip\"")
    );
    let mut zip = zip::ZipArchive::new(Cursor::new(res.body)).unwrap();
    let want = fixture["files"].as_array().unwrap();
    assert_eq!(zip.len(), want.len());
    for (i, file) in want.iter().enumerate() {
        let mut entry = zip.by_index(i).unwrap();
        let path = format!("knowledge/{}", file["path"].as_str().unwrap());
        assert_eq!(entry.name(), path, "entry {i}");
        let mut text = String::new();
        entry.read_to_string(&mut text).unwrap();
        assert_eq!(text, file["content"].as_str().unwrap(), "{path}");
    }
}

#[test]
fn export_of_an_empty_database() {
    let host = TestHost::new();
    let res = host.call("GET", "/api/v1/export/okf");
    assert_eq!(res.status, 200);
    let zip = zip::ZipArchive::new(Cursor::new(res.body)).unwrap();
    let names: Vec<&str> = zip.file_names().collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

//! Enrichment on save: every failure falls back and the bookmark is saved.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use bookmarks_worker::host::HostError;
use common::{TestHost, json};
use serde_json::{Value, json};

const PAGE: &str = "https://blog.example.com/post";
const HTML: &str = r#"<html><head><title>Ignored</title>
<meta property="og:title" content="Écrire en Rust — 東京">
<meta name="description" content="A post about Rust.">
</head><body>…</body></html>"#;

fn save(host: &TestHost, body: &Value) -> Value {
    let res = host.write("POST", "/api/v1/bookmarks", body);
    assert_eq!(res.status, 201, "{}", String::from_utf8_lossy(&res.body));
    json(&res)["data"].clone()
}

#[test]
fn no_ai_key_gives_other_and_page_metadata() {
    let host = TestHost::new();
    host.answer(PAGE, 200, HTML);
    let data = save(&host, &json!({ "url": PAGE }));
    assert_eq!(data["bookmark"]["title"], "Écrire en Rust — 東京");
    assert_eq!(data["bookmark"]["description"], "A post about Rust.");
    assert_eq!(data["bookmark"]["category"]["slug"], "other");
    assert_eq!(data["bookmark"]["tags"], json!(["other"]));
    assert_eq!(data["enrichment"]["titleSource"], "page");
    assert_eq!(data["enrichment"]["categorySource"], "fallback");
    assert!(
        data["enrichment"]["notes"][0]
            .as_str()
            .unwrap()
            .contains("No AI provider")
    );
}

#[test]
fn unreachable_page_still_saves_with_the_domain() {
    for (err, note) in [
        (Some(HostError::Timeout), "did not answer"),
        (Some(HostError::Upstream), "could not be fetched"),
        (None, "HTTP 503"),
    ] {
        let host = TestHost::new();
        match err {
            Some(e) => host.fail(PAGE, e),
            None => host.answer(PAGE, 503, "down"),
        }
        let data = save(&host, &json!({ "url": PAGE }));
        assert_eq!(data["bookmark"]["title"], "blog.example.com");
        assert_eq!(data["enrichment"]["titleSource"], "domain");
        let notes = data["enrichment"]["notes"].to_string();
        assert!(notes.contains(note), "{notes}");
    }
}

#[test]
fn page_fetch_is_capped() {
    let host = TestHost::new();
    let big = format!("{HTML}{}", "x".repeat(3 * 1024 * 1024));
    host.answer(PAGE, 200, big);
    let data = save(&host, &json!({ "url": PAGE }));
    assert_eq!(data["bookmark"]["title"], "Écrire en Rust — 東京");
    assert!(
        data["enrichment"]["notes"]
            .to_string()
            .contains("larger than")
    );
    let sent = host.fetched.borrow();
    assert_eq!(sent[0].max_bytes, bookmarks_core::limits::MAX_HTML_BYTES);
    assert!(sent[0].timeout_ms <= 10_000);
}

const ANTHROPIC: &str = "https://api.anthropic.com/v1/messages";

#[test]
fn anthropic_picks_the_category() {
    let host = TestHost::new();
    host.set_var("ANTHROPIC_API_KEY", "sk-test");
    host.answer(PAGE, 200, HTML);
    host.answer(
        ANTHROPIC,
        200,
        r#"{"content":[{"type":"text","text":"{\"slug\":\"technology\"}"}]}"#,
    );
    let data = save(&host, &json!({ "url": PAGE }));
    assert_eq!(data["bookmark"]["category"]["slug"], "technology");
    assert_eq!(data["enrichment"]["categorySource"], "ai");
    let sent = host.fetched.borrow();
    let call = sent.iter().find(|o| o.url == ANTHROPIC).unwrap();
    assert_eq!(call.method, "POST");
    let body: Value = serde_json::from_str(call.body.as_deref().unwrap()).unwrap();
    assert_eq!(body["model"], "claude-haiku-5-5");
    assert_eq!(body["thinking"], json!({ "type": "disabled" }));
    assert!(
        body["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("technology")
    );
    assert!(
        call.headers
            .iter()
            .any(|(k, v)| *k == "x-api-key" && v == "sk-test")
    );
}

#[test]
fn ai_failures_fall_back_to_other() {
    for (status, body) in [
        (500, "{}"),
        (200, r#"{"content":[{"type":"text","text":"cats"}]}"#),
        (200, "not json"),
    ] {
        let host = TestHost::new();
        host.set_var("ANTHROPIC_API_KEY", "sk-test");
        host.answer(PAGE, 200, HTML);
        host.answer(ANTHROPIC, status, body);
        let data = save(&host, &json!({ "url": PAGE }));
        assert_eq!(
            data["bookmark"]["category"]["slug"], "other",
            "{status} {body}"
        );
        assert_eq!(data["enrichment"]["categorySource"], "fallback");
    }
    let host = TestHost::new();
    host.set_var("ANTHROPIC_API_KEY", "sk-test");
    host.fail(ANTHROPIC, HostError::Timeout);
    let data = save(&host, &json!({ "url": PAGE, "title": "Given" }));
    assert_eq!(data["bookmark"]["title"], "Given");
    assert_eq!(data["bookmark"]["category"]["slug"], "other");
}

#[test]
fn openai_is_used_when_chosen() {
    let host = TestHost::new();
    host.set_var("AI_PROVIDER", "openai");
    host.set_var("OPENAI_API_KEY", "sk-oa");
    host.answer(
        "https://api.openai.com/v1/chat/completions",
        200,
        r#"{"choices":[{"message":{"content":"{\"slug\":\"japan\"}"}}]}"#,
    );
    let data = save(&host, &json!({ "url": PAGE, "title": "Kyoto trip" }));
    assert_eq!(data["bookmark"]["category"]["slug"], "japan");
}

#[test]
fn youtube_uses_oembed() {
    let host = TestHost::new();
    let url = "https://www.youtube.com/watch?v=abc";
    host.answer(
        "https://www.youtube.com/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3Dabc&format=json",
        200,
        r#"{"title":"A talk","author_name":"Ferris"}"#,
    );
    let data = save(&host, &json!({ "url": url, "categorySlug": "technology" }));
    assert_eq!(data["bookmark"]["title"], "A talk");
    assert_eq!(data["bookmark"]["description"], "YouTube video by Ferris");
    assert_eq!(data["enrichment"]["titleSource"], "youtube_oembed");
}

#[test]
fn social_uses_supadata_then_falls_back_to_the_page() {
    let url = "https://www.tiktok.com/@ferris/video/1";
    let supadata = "https://api.supadata.ai/v1/metadata?url=https%3A%2F%2Fwww.tiktok.com%2F%40ferris%2Fvideo%2F1";

    let host = TestHost::new();
    host.set_var("SUPADATA_API_KEY", "sd-test");
    host.answer(
        supadata,
        200,
        r#"{"title":"Crab dance","description":"A short video."}"#,
    );
    let data = save(&host, &json!({ "url": url }));
    assert_eq!(data["bookmark"]["title"], "Crab dance");
    assert_eq!(data["bookmark"]["description"], "A short video.");
    assert_eq!(data["enrichment"]["titleSource"], "metadata_api");
    let sent = host.fetched.borrow();
    let call = sent.iter().find(|o| o.url == supadata).unwrap();
    assert!(
        call.headers
            .iter()
            .any(|(k, v)| *k == "x-api-key" && v == "sd-test")
    );
    drop(sent);

    // The metadata service fails: the page's own HTML is used, and the save goes on.
    let host = TestHost::new();
    host.set_var("SUPADATA_API_KEY", "sd-test");
    host.answer(supadata, 500, "{}");
    host.answer(url, 200, HTML);
    let data = save(&host, &json!({ "url": url }));
    assert_eq!(data["bookmark"]["title"], "Écrire en Rust — 東京");
    assert_eq!(data["enrichment"]["titleSource"], "page");

    // No key: the metadata service is never called.
    let host = TestHost::new();
    host.answer(url, 200, HTML);
    let data = save(&host, &json!({ "url": url }));
    assert_eq!(data["enrichment"]["titleSource"], "page");
    assert!(!host.fetched_urls().iter().any(|u| u.contains("supadata")));
}

#[test]
fn bad_input_is_refused_before_any_fetch() {
    let host = TestHost::new();
    for body in [
        json!({ "url": "mailto:x@example.com" }),
        json!({ "url": "not a url" }),
        json!({ "url": PAGE, "title": "" }),
    ] {
        let res = host.write("POST", "/api/v1/bookmarks", &body);
        assert_eq!(res.status, 400, "{body}");
    }
    let res = host.write(
        "POST",
        "/api/v1/bookmarks",
        &json!({ "url": PAGE, "categorySlug": "nope" }),
    );
    assert_eq!(res.status, 404);
    assert!(host.fetched_urls().is_empty());
}

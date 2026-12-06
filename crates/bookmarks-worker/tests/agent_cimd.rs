//! Client ID Metadata Documents: fetched, checked, cached.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::TestHost;
use common::auth::body;
use common::oauth::{MCP, REDIRECT, query};
use serde_json::json;

const DOC_URL: &str = "https://app.example.com/oauth/client.json";

fn serve(host: &TestHost, doc: &serde_json::Value) {
    host.answer(DOC_URL, 200, doc.to_string());
}

fn good() -> serde_json::Value {
    json!({
        "client_id": DOC_URL,
        "client_name": "Example Agent",
        "redirect_uris": [REDIRECT, "http://127.0.0.1:3000/callback"],
        "token_endpoint_auth_method": "none",
    })
}

#[test]
fn metadata_document_clients_complete_the_flow() {
    let host = TestHost::for_auth();
    serve(&host, &good());
    let o = host.owner();
    let page = host.authorize_get(&TestHost::auth_params(DOC_URL, MCP), &o.cookie);
    assert_eq!(page.status, 200);
    assert!(body(&page).contains("Example Agent"));
    let code = host.code(&o, DOC_URL, MCP);
    let res = host.exchange(DOC_URL, &code);
    assert_eq!(res.status, 200, "{}", body(&res));
    // Cached: one fetch for the page, the consent and the token call.
    assert_eq!(host.fetched_urls(), vec![DOC_URL.to_owned()]);

    // A loopback redirect may use any port.
    let mut params = TestHost::auth_params(DOC_URL, MCP);
    params.retain(|(k, _)| k != "redirect_uri");
    params.push((
        "redirect_uri".into(),
        "http://127.0.0.1:49152/callback".into(),
    ));
    let page = host.authorize_get(&params, &o.cookie);
    assert_eq!(page.status, 200);
    assert!(body(&page).contains("runs on your own computer"));
    let res = host.consent(&o, &params, "allow");
    assert!(query(&res, "code").is_some());
}

#[test]
fn bad_documents_are_refused() {
    let o_host = TestHost::for_auth();
    let o = o_host.owner();
    let mut wrong_id = good();
    wrong_id["client_id"] = json!("https://other.example.com/c.json");
    let mut secret = good();
    secret["token_endpoint_auth_method"] = json!("client_secret_basic");
    let mut no_name = good();
    no_name.as_object_mut().unwrap().remove("client_name");
    let mut bad_uri = good();
    bad_uri["redirect_uris"] = json!(["http://evil.test/cb"]);
    for doc in [wrong_id, secret, no_name, bad_uri] {
        o_host.db.execute("DELETE FROM oauth_clients", []).unwrap();
        serve(&o_host, &doc);
        let res = o_host.authorize_get(&TestHost::auth_params(DOC_URL, MCP), &o.cookie);
        assert_eq!(res.status, 400, "{doc}");
        assert!(res.header_value("location").is_none());
    }
    // Not a valid client id URL: never fetched.
    let before = o_host.fetched_urls().len();
    let ip = TestHost::auth_params("https://127.0.0.1/c.json", MCP);
    assert_eq!(o_host.authorize_get(&ip, &o.cookie).status, 400);
    assert_eq!(o_host.fetched_urls().len(), before);
}

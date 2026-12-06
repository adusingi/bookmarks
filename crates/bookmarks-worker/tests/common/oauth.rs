//! OAuth helpers: owner session, client registration, consent, token calls.

use bookmarks_worker::auth;
use bookmarks_worker::http::Response;
use serde_json::{Value, json};
use url::Url;

use super::auth::{form, location};
use super::{TestHost, json as body_json, request};

/// RFC 7636 appendix B.
pub const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
pub const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
pub const REDIRECT: &str = "https://client.test/callback";
pub const MCP: &str = "https://bookmarks.test/mcp";
pub const API: &str = "https://bookmarks.test/api/v1";

/// A signed-in owner: the cookie header and the CSRF token.
pub struct Owner {
    pub cookie: String,
    pub csrf: String,
}

/// Tokens from one flow.
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub client_id: String,
}

impl TestHost {
    pub fn owner(&self) -> Owner {
        let cookie = format!("bookmarks_session={}", self.sign_in());
        let req = request("GET", "/admin").with_header("cookie", &cookie);
        let csrf = pollster::block_on(auth::page_owner(self, &req))
            .unwrap()
            .csrf_token();
        Owner { cookie, csrf }
    }

    /// `POST /oauth/register` with this JSON.
    pub fn register_raw(&self, meta: &Value) -> Response {
        let mut req =
            request("POST", "/oauth/register").with_header("content-type", "application/json");
        req.body = serde_json::to_vec(meta).unwrap();
        self.send(&req)
    }

    /// A public client with [`REDIRECT`].
    pub fn register(&self) -> String {
        let res = self.register_raw(&json!({
            "client_name": "Test Agent",
            "redirect_uris": [REDIRECT],
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
        }));
        assert_eq!(res.status, 201);
        body_json(&res)["client_id"].as_str().unwrap().to_owned()
    }

    /// The authorization request fields of a valid request.
    pub fn auth_params(client_id: &str, resource: &str) -> Vec<(String, String)> {
        [
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", REDIRECT),
            ("code_challenge", CHALLENGE),
            ("code_challenge_method", "S256"),
            ("scope", "read write"),
            ("state", "xyz"),
            ("resource", resource),
        ]
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
    }

    /// `GET /oauth/authorize?…` with the owner's cookie (or none).
    pub fn authorize_get(&self, params: &[(String, String)], cookie: &str) -> Response {
        let q = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(params)
            .finish();
        let req = request("GET", &format!("/oauth/authorize?{q}")).with_header("cookie", cookie);
        self.send(&req)
    }

    /// The consent form `POST` with `decision`.
    pub fn consent(&self, o: &Owner, params: &[(String, String)], decision: &str) -> Response {
        let mut fields: Vec<(&str, &str)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        fields.push(("csrf_token", &o.csrf));
        fields.push(("decision", decision));
        self.send(&form("/oauth/authorize", &fields, &o.cookie))
    }

    /// `POST /oauth/token` with these fields.
    pub fn token_call(&self, fields: &[(&str, &str)]) -> Response {
        self.send(&form("/oauth/token", fields, ""))
    }

    /// A code for `client_id` and `resource`.
    pub fn code(&self, o: &Owner, client_id: &str, resource: &str) -> String {
        let res = self.consent(o, &Self::auth_params(client_id, resource), "allow");
        assert_eq!(res.status, 303, "{}", String::from_utf8_lossy(&res.body));
        query(&res, "code").unwrap()
    }

    /// Exchange `code`.
    pub fn exchange(&self, client_id: &str, code: &str) -> Response {
        self.token_call(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", REDIRECT),
            ("code_verifier", VERIFIER),
        ])
    }

    /// The whole flow for a new client.
    pub fn oauth_flow(&self, o: &Owner, resource: &str) -> Tokens {
        let client_id = self.register();
        let code = self.code(o, &client_id, resource);
        let res = self.exchange(&client_id, &code);
        assert_eq!(res.status, 200, "{}", String::from_utf8_lossy(&res.body));
        tokens(&res, client_id)
    }

    pub fn refresh(&self, client_id: &str, refresh: &str) -> Response {
        self.token_call(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh),
        ])
    }

    /// A bearer write of a category at `/api/v1`.
    pub fn bearer_write(&self, token: &str, slug: &str) -> Response {
        let mut req = request("POST", "/api/v1/categories")
            .with_header("authorization", &format!("Bearer {token}"))
            .with_header("content-type", "application/json");
        req.body = serde_json::to_vec(&json!({ "name": slug, "slug": slug })).unwrap();
        self.send(&req)
    }
}

pub fn tokens(res: &Response, client_id: String) -> Tokens {
    let body = body_json(res);
    Tokens {
        access: body["access_token"].as_str().unwrap().to_owned(),
        refresh: body["refresh_token"].as_str().unwrap().to_owned(),
        client_id,
    }
}

/// Query parameter `name` of the redirect `Location`.
pub fn query(res: &Response, name: &str) -> Option<String> {
    let url = Url::parse(location(res)).ok()?;
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

pub fn error_code(res: &Response) -> String {
    body_json(res)["error"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

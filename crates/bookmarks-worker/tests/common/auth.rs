//! Sign-in helpers: forms, cookies and a full magic-link sign-in.

use bookmarks_worker::http::{Request, Response};
use url::form_urlencoded;

use super::{TestHost, request};

pub const OWNER: &str = "owner@example.com";

/// The value `name` gets in the response's `Set-Cookie` headers.
pub fn set_cookie(res: &Response, name: &str) -> Option<String> {
    res.headers
        .iter()
        .filter(|(k, _)| *k == "set-cookie")
        .filter_map(|(_, v)| v.split(';').next()?.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
}

/// The full `Set-Cookie` header for `name`.
pub fn set_cookie_header(res: &Response, name: &str) -> Option<String> {
    res.headers
        .iter()
        .find(|(k, v)| *k == "set-cookie" && v.starts_with(&format!("{name}=")))
        .map(|(_, v)| v.clone())
}

pub fn location(res: &Response) -> &str {
    res.header_value("location").unwrap_or_default()
}

pub fn body(res: &Response) -> String {
    String::from_utf8(res.body.clone()).unwrap()
}

/// A form `POST` with these fields and cookies.
pub fn form(path: &str, fields: &[(&str, &str)], cookies: &str) -> Request {
    let mut req = request("POST", path)
        .with_header("content-type", "application/x-www-form-urlencoded")
        .with_header("cookie", cookies);
    req.body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
        .into_bytes();
    req
}

impl TestHost {
    /// A host with `OWNER_EMAIL` set and no email provider.
    pub fn for_auth() -> Self {
        let host = Self::new();
        host.set_var("OWNER_EMAIL", OWNER);
        host
    }

    /// The pre-session CSRF token from `GET /login`.
    pub fn login_csrf(&self) -> String {
        let res = self.call("GET", "/login");
        assert_eq!(res.status, 200);
        set_cookie(&res, "bookmarks_login_csrf").unwrap()
    }

    /// A pre-session form `POST` with a valid CSRF token.
    pub fn login_form(&self, path: &str, fields: &[(&str, &str)]) -> Response {
        let csrf = self.login_csrf();
        let mut all = vec![("csrf_token", csrf.as_str())];
        all.extend_from_slice(fields);
        self.send(&form(path, &all, &format!("bookmarks_login_csrf={csrf}")))
    }

    /// Ask for a magic link for `email` and return the token that was
    /// logged (no email provider), if any.
    pub fn ask_link(&self, email: &str) -> Option<String> {
        self.logs.borrow_mut().clear();
        let res = self.login_form("/login", &[("email", email), ("next", "/admin")]);
        assert_eq!(res.status, 303);
        let logs = self.logs.borrow();
        logs.iter()
            .find_map(|l| l.split("/login/email?token=").nth(1))
            .map(str::to_owned)
    }

    /// Use a magic-link token.
    pub fn use_link(&self, token: &str) -> Response {
        self.login_form("/login/email", &[("token", token)])
    }

    /// Sign in by magic link; returns the session cookie value.
    pub fn sign_in(&self) -> String {
        let token = self.ask_link(OWNER).unwrap();
        let res = self.use_link(&token);
        assert_eq!(res.status, 303, "{}", body(&res));
        set_cookie(&res, "bookmarks_session").unwrap()
    }
}

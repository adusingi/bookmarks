//! `/oauth/authorize`: the owner's consent. `GET` (signed in) checks the
//! request and shows the consent page; its form `POST`s back here with the
//! session's CSRF token, and the answer redirects to the client with a code
//! (or `access_denied`), `state` and `iss` (RFC 9207).
//!
//! A bad `client_id` or `redirect_uri` is shown on the page, never
//! redirected to (OAuth 2.1 §4.1.2.1). Other errors go back to the client.

use askama::Template;
use url::Url;

use super::client::{self, Client, ClientError, MAX_URI_LEN, is_loopback};
use super::metadata::{audience, issuer};
use super::store::{self, Code, Consent};
use crate::auth::forms::form_field;
use crate::auth::page::{html, redirect};
use crate::auth::scope::AccessScope;
use crate::auth::{OwnerSession, login_redirect, page_owner};
use crate::host::Host;
use crate::http::{Request, Response};

#[derive(Template, Debug, Default)]
#[template(path = "consent.html")]
struct ConsentPage {
    error: Option<String>,
    csrf: String,
    client_name: String,
    client_id: String,
    client_kind: &'static str,
    redirect_uri: String,
    redirect_host: String,
    loopback: bool,
    code_challenge: String,
    scope: &'static str,
    write: bool,
    resource: String,
    state: Option<String>,
}

fn page(p: &ConsentPage, status: u16) -> Response {
    match p.render() {
        Ok(body) => html(status, body),
        Err(_) => html(500, "Internal error; retry later".to_owned()),
    }
}

fn refuse(status: u16, msg: &str) -> Response {
    page(
        &ConsentPage {
            error: Some(msg.to_owned()),
            ..ConsentPage::default()
        },
        status,
    )
}

/// A checked authorization request.
struct Checked {
    client: Client,
    redirect_uri: String,
    state: Option<String>,
    challenge: String,
    scope: AccessScope,
    resource: String,
}

/// The value of parameter `name` (query on `GET`, form on `POST`).
fn param(req: &Request, name: &str) -> Option<String> {
    let v = if req.method == "POST" {
        form_field(req, name)
    } else {
        req.query(name)
    };
    v.filter(|v| !v.is_empty())
}

/// The client redirect carrying `pairs`, `state` and `iss`.
fn back(req: &Request, uri: &str, state: Option<&str>, pairs: &[(&str, &str)]) -> Response {
    let Ok(mut url) = Url::parse(uri) else {
        return refuse(400, "The redirect URI is not valid.");
    };
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in pairs {
            q.append_pair(k, v);
        }
        if let Some(s) = state {
            q.append_pair("state", s);
        }
        q.append_pair("iss", &issuer(req));
    }
    redirect(url.as_str())
}

async fn check(host: &dyn Host, req: &Request) -> Result<Checked, Response> {
    let client_id = param(req, "client_id")
        .filter(|c| c.len() <= MAX_URI_LEN)
        .ok_or_else(|| refuse(400, "The request has no client_id."))?;
    let client = match client::find(host, &client_id).await {
        Ok(c) => c,
        Err(ClientError::Invalid(why)) => {
            return Err(refuse(400, &format!("This app cannot connect: {why}.")));
        }
        Err(ClientError::Storage) => return Err(refuse(500, "Internal error; retry later.")),
    };
    let redirect_uri = match (param(req, "redirect_uri"), client.redirect_uris.as_slice()) {
        (Some(uri), _) if client.allows_redirect(&uri) => uri,
        (None, [only]) => only.clone(),
        _ => {
            return Err(refuse(
                400,
                "The redirect URI is not registered for this app.",
            ));
        }
    };
    let state = param(req, "state");
    let fail = |code: &str, desc: &str| {
        back(
            req,
            &redirect_uri,
            state.as_deref(),
            &[("error", code), ("error_description", desc)],
        )
    };
    if param(req, "response_type").as_deref() != Some("code") {
        return Err(fail(
            "unsupported_response_type",
            "response_type must be code",
        ));
    }
    let challenge = param(req, "code_challenge").unwrap_or_default();
    let s256 = param(req, "code_challenge_method").as_deref() == Some("S256");
    if !s256 || !crate::auth::crypto::is_token_shaped(&challenge) {
        return Err(fail(
            "invalid_request",
            "PKCE is required: code_challenge with code_challenge_method=S256",
        ));
    }
    let Some(scope) = AccessScope::from_oauth(param(req, "scope").as_deref()) else {
        return Err(fail("invalid_scope", "Scopes are read and write"));
    };
    let Some(resource) = audience(req, param(req, "resource").as_deref()) else {
        return Err(fail(
            "invalid_target",
            "resource must be this server's /mcp or /api/v1",
        ));
    };
    Ok(Checked {
        client,
        redirect_uri,
        state,
        challenge,
        scope,
        resource,
    })
}

/// Answer `GET` or `POST /oauth/authorize`.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let Some(session) = page_owner(host, req).await else {
        return if req.method == "POST" {
            refuse(401, "You are signed out. Start again from the app.")
        } else {
            login_redirect(req)
        };
    };
    let checked = match check(host, req).await {
        Ok(c) => c,
        Err(res) => return res,
    };
    if req.method == "POST" {
        decide(host, req, &session, checked).await
    } else {
        consent(&session, checked)
    }
}

fn consent(session: &OwnerSession, c: Checked) -> Response {
    let url = Url::parse(&c.redirect_uri).ok();
    let redirect_host = url
        .as_ref()
        .map(|u| u.host_str().unwrap_or(u.scheme()).to_owned())
        .unwrap_or_default();
    let kind = if c.client.client_id.starts_with("https://") {
        "identified by its web address"
    } else {
        "registered itself; its name is not verified"
    };
    page(
        &ConsentPage {
            error: None,
            csrf: session.csrf_token(),
            client_name: c.client.client_name,
            client_id: c.client.client_id,
            client_kind: kind,
            redirect_uri: c.redirect_uri,
            redirect_host,
            loopback: url.as_ref().is_some_and(is_loopback),
            code_challenge: c.challenge,
            scope: c.scope.as_str(),
            write: c.scope == AccessScope::Write,
            resource: c.resource,
            state: c.state,
        },
        200,
    )
}

async fn decide(host: &dyn Host, req: &Request, session: &OwnerSession, c: Checked) -> Response {
    if !session.verify_csrf(&form_field(req, "csrf_token").unwrap_or_default()) {
        return refuse(403, "The form expired. Start again from the app.");
    }
    let scope = match form_field(req, "decision").as_deref() {
        Some("allow") => c.scope,
        Some("allow_read") => AccessScope::Read,
        _ => {
            return back(
                req,
                &c.redirect_uri,
                c.state.as_deref(),
                &[
                    ("error", "access_denied"),
                    ("error_description", "The owner said no"),
                ],
            );
        }
    };
    let code = Code {
        consent: Consent {
            client_id: c.client.client_id,
            client_name: c.client.client_name,
            scope,
            resource: c.resource,
        },
        redirect_uri: c.redirect_uri.clone(),
        code_challenge: c.challenge,
    };
    match store::insert_code(host, &code).await {
        Ok(raw) => back(req, &c.redirect_uri, c.state.as_deref(), &[("code", &raw)]),
        Err(_) => refuse(500, "Internal error; retry later."),
    }
}

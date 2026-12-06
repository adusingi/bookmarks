//! `/admin/tokens` ("Agent access"): make, list and revoke personal access
//! tokens, and list and revoke OAuth grants. Only a browser session with
//! its CSRF token gets here; a token can never make or revoke tokens.

use askama::Template;

use crate::auth::forms::form_field;
use crate::auth::oauth::store::{self as oauth_store, GrantInfo};
use crate::auth::page::{html, redirect};
use crate::auth::pat::{self, MAX_NAME_CHARS, PatInfo};
use crate::auth::scope::AccessScope;
use crate::auth::{OwnerSession, login_redirect, page_owner};
use crate::host::Host;
use crate::http::{Request, Response};

/// The page path.
pub const TOKENS_PATH: &str = "/admin/tokens";
const REVOKE_PATH: &str = "/admin/tokens/revoke";
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// True for the paths this module answers.
#[must_use]
pub fn is_admin_tokens_path(path: &str) -> bool {
    path == TOKENS_PATH || path == REVOKE_PATH
}

struct PatRow {
    id: i64,
    name: String,
    hint: String,
    scope: &'static str,
    created: String,
    expires: String,
    last_used: String,
    status: &'static str,
    live: bool,
}

struct GrantRow {
    id: i64,
    client_name: String,
    client_id: String,
    scope: &'static str,
    resource: String,
    created: String,
    last_used: String,
}

#[derive(Template)]
#[template(path = "tokens.html")]
struct TokensPage {
    csrf: String,
    notice: Option<String>,
    error: Option<String>,
    new_token: Option<String>,
    tokens: Vec<PatRow>,
    grants: Vec<GrantRow>,
}

/// `YYYY-MM-DD HH:MM` (UTC) of a millisecond time.
fn when(ms: Option<i64>, none: &str) -> String {
    ms.map_or_else(
        || none.to_owned(),
        |ms| {
            let text = crate::store::now_text(ms);
            format!("{} {}", &text[..10], &text[11..16])
        },
    )
}

fn pat_row(t: PatInfo, now: i64) -> PatRow {
    let expired = t.expires_at.is_some_and(|e| e <= now);
    let status = match (t.revoked_at.is_some(), expired) {
        (true, _) => "revoked",
        (false, true) => "expired",
        _ => "active",
    };
    PatRow {
        id: t.id,
        name: t.name,
        hint: t.hint,
        scope: t.scope.as_str(),
        created: when(Some(t.created_at), ""),
        expires: when(t.expires_at, "never"),
        last_used: when(t.last_used_at, "never"),
        status,
        live: status == "active",
    }
}

fn grant_row(g: GrantInfo) -> GrantRow {
    GrantRow {
        id: g.id,
        client_name: g.consent.client_name,
        client_id: g.consent.client_id,
        scope: g.consent.scope.as_str(),
        resource: g.consent.resource,
        created: when(Some(g.created_at), ""),
        last_used: when(g.last_used_at, "never"),
    }
}

async fn render(
    host: &dyn Host,
    session: &OwnerSession,
    status: u16,
    msg: (Option<String>, Option<String>),
    new_token: Option<String>,
) -> Response {
    let now = host.now_ms();
    let (Ok(tokens), Ok(grants)) = (pat::list(host).await, oauth_store::list_grants(host).await)
    else {
        return html(500, "Internal error; retry later.".to_owned());
    };
    let page = TokensPage {
        csrf: session.csrf_token(),
        notice: msg.0,
        error: msg.1,
        new_token,
        tokens: tokens.into_iter().map(|t| pat_row(t, now)).collect(),
        grants: grants.into_iter().map(grant_row).collect(),
    };
    match page.render() {
        Ok(body) => html(status, body),
        Err(_) => html(500, "Internal error; retry later.".to_owned()),
    }
}

/// Answer `/admin/tokens` and `/admin/tokens/revoke`.
pub async fn handle(host: &dyn Host, req: &Request) -> Response {
    let Some(session) = page_owner(host, req).await else {
        return login_redirect(req);
    };
    let path = req.url.path();
    match req.method.as_str() {
        "GET" | "HEAD" if path == TOKENS_PATH => {
            let notice = match req.query("revoked").as_deref() {
                Some("token") => Some("The token is revoked.".to_owned()),
                Some("connection") => Some("The app is disconnected.".to_owned()),
                Some("all") => Some("Every token and connected app is revoked.".to_owned()),
                _ => None,
            };
            render(host, &session, 200, (notice, None), None).await
        }
        "POST" => {
            if !session.verify_csrf(&form_field(req, "csrf_token").unwrap_or_default()) {
                let msg = "The form expired. Reload the page and try again.".to_owned();
                return render(host, &session, 403, (None, Some(msg)), None).await;
            }
            if path == TOKENS_PATH {
                create(host, req, &session).await
            } else {
                revoke(host, req).await
            }
        }
        _ => html(405, "Method not allowed".to_owned()).header("allow", "GET, POST"),
    }
}

async fn create(host: &dyn Host, req: &Request, session: &OwnerSession) -> Response {
    let name = form_field(req, "name").unwrap_or_default();
    let name = name.trim();
    let scope = form_field(req, "scope")
        .as_deref()
        .and_then(AccessScope::parse);
    let days = match form_field(req, "expires_days").as_deref() {
        None | Some("" | "never") => Ok(None),
        Some(d) => d
            .parse::<i64>()
            .ok()
            .filter(|d| (1..=3650).contains(d))
            .map(Some)
            .ok_or(()),
    };
    let (Some(scope), Ok(days)) = (scope, days) else {
        let msg = "Choose a scope (read or write) and an expiry.".to_owned();
        return render(host, session, 400, (None, Some(msg)), None).await;
    };
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        let msg = format!("Give the token a name of 1 to {MAX_NAME_CHARS} characters.");
        return render(host, session, 400, (None, Some(msg)), None).await;
    }
    let expires = days.map(|d| host.now_ms().saturating_add(d.saturating_mul(DAY_MS)));
    match pat::create(host, name, scope, expires).await {
        Ok(token) => {
            let notice = "Copy the token now: it is shown only once.".to_owned();
            render(host, session, 200, (Some(notice), None), Some(token)).await
        }
        Err(_) => html(500, "Internal error; retry later.".to_owned()),
    }
}

async fn revoke(host: &dyn Host, req: &Request) -> Response {
    let id = form_field(req, "id").and_then(|i| i.parse::<i64>().ok());
    let result = match (form_field(req, "kind").as_deref(), id) {
        (Some("token"), Some(id)) => pat::revoke(host, Some(id)).await.map(|_| "token"),
        (Some("grant"), Some(id)) => oauth_store::revoke_grant(host, Some(id))
            .await
            .map(|_| "connection"),
        (Some("all"), _) => match pat::revoke(host, None).await {
            Ok(_) => oauth_store::revoke_grant(host, None).await.map(|_| "all"),
            Err(e) => Err(e),
        },
        _ => return html(400, "Bad revoke form.".to_owned()),
    };
    match result {
        Ok(what) => redirect(&format!("{TOKENS_PATH}?revoked={what}")),
        Err(_) => html(500, "Internal error; retry later.".to_owned()),
    }
}

//! The `/login` page (askama, `templates/login.html`) and the small
//! response helpers of the sign-in routes.

use askama::Template;
use url::form_urlencoded;

use crate::http::Response;

/// Where a sign-in goes when no `next` is given.
pub const DEFAULT_NEXT: &str = "/admin";

/// The sign-in page. Plain semantic HTML with the board's class names
/// (`board-page`, `board-shell`, …) plus `auth-*` classes for the forms.
#[derive(Template, Debug, Default)]
#[template(path = "login.html")]
pub struct LoginPage {
    /// A neutral message (link sent, signed out).
    pub notice: Option<String>,
    /// A failure message.
    pub error: Option<String>,
    /// The pre-session CSRF token of the forms.
    pub csrf: String,
    /// Where to go after sign-in (a safe local path).
    pub next: String,
    /// `next`, encoded for a query string.
    pub next_query: String,
    /// Show "Continue with Google".
    pub google: bool,
    /// Show the `ADMIN_PASSWORD` form.
    pub password: bool,
    /// Confirm mode: the magic-link token to post.
    pub confirm_token: Option<String>,
}

impl LoginPage {
    /// A page for `next` with this CSRF token.
    #[must_use]
    pub fn new(csrf: String, next: &str) -> Self {
        Self {
            csrf,
            next: next.to_owned(),
            next_query: form_urlencoded::byte_serialize(next.as_bytes()).collect(),
            ..Self::default()
        }
    }

    /// Render with `status`.
    #[must_use]
    pub fn respond(&self, status: u16) -> Response {
        match self.render() {
            Ok(body) => html(status, body),
            Err(_) => html(500, "Internal error; retry later".to_owned()),
        }
    }
}

/// An HTML response that no cache keeps and no frame shows.
#[must_use]
pub fn html(status: u16, body: String) -> Response {
    secure_headers(Response::empty(status))
        .header("content-type", "text/html; charset=utf-8")
        .with_body(body.into_bytes())
}

/// A `303 See Other` to a local path.
#[must_use]
pub fn redirect(location: &str) -> Response {
    secure_headers(Response::empty(303)).header("location", location)
}

fn secure_headers(res: Response) -> Response {
    res.header("cache-control", "no-store")
        .header("referrer-policy", "no-referrer")
        .header("x-content-type-options", "nosniff")
        .header("content-security-policy", "frame-ancestors 'none'")
}

/// `next` when it is a safe local path, else [`DEFAULT_NEXT`]. Refuses
/// other origins (`//host`, `/\host`, `https:`), control characters and
/// the sign-in routes themselves.
#[must_use]
pub fn safe_next(next: Option<&str>) -> String {
    let Some(next) = next.map(str::trim) else {
        return DEFAULT_NEXT.to_owned();
    };
    let local = next.starts_with('/')
        && !next.starts_with("//")
        && !next.starts_with("/\\")
        && !next.chars().any(char::is_control)
        && next.len() <= 4096
        && !next.starts_with("/login")
        && !next.starts_with("/logout");
    if local {
        next.to_owned()
    } else {
        DEFAULT_NEXT.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_stays_local() {
        assert_eq!(safe_next(Some("/admin?x=1")), "/admin?x=1");
        assert_eq!(safe_next(Some("/save?url=a")), "/save?url=a");
        for bad in [
            "//evil.test",
            "/\\evil.test",
            "https://evil.test",
            "",
            "/login",
            "/a\nb",
        ] {
            assert_eq!(safe_next(Some(bad)), DEFAULT_NEXT, "{bad:?}");
        }
        assert_eq!(safe_next(None), DEFAULT_NEXT);
    }

    #[test]
    fn page_escapes_values() {
        let mut page = LoginPage::new("tok".into(), "/admin?a=\"<b>");
        page.error = Some("<script>".into());
        let body = String::from_utf8(page.respond(200).body).unwrap();
        // The page's own scripts (theme, app.js) aside, nothing is raw.
        assert!(!body.contains("role=\"alert\"><script>"));
        assert!(
            body.contains("role=\"alert\">&#60;script&#62;</p>"),
            "{body}"
        );
        assert!(
            body.contains("value=\"/admin?a=&#34;&#60;b&#62;\""),
            "{body}"
        );
        assert!(body.contains("name=\"csrf_token\" value=\"tok\""));
    }
}

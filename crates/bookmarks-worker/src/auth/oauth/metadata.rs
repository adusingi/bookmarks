//! Discovery: protected resource metadata (RFC 9728), authorization server
//! metadata (RFC 8414), the audiences tokens may be bound to (RFC 8707) and
//! the `WWW-Authenticate` challenges of the resource server.

use serde_json::{Value, json};
use url::Url;

use crate::http::Request;

/// Path of the MCP endpoint (ticket 07): the main protected resource.
pub const MCP_PATH: &str = "/mcp";
/// Path of the REST API: the second protected resource.
pub const API_PATH: &str = "/api/v1";
/// RFC 9728 well-known prefix.
pub const PRM_PATH: &str = "/.well-known/oauth-protected-resource";
/// RFC 8414 well-known path (the issuer has no path).
pub const AS_PATH: &str = "/.well-known/oauth-authorization-server";

/// The issuer: the request's origin (`https://bookmarks.mobayilo.com`).
#[must_use]
pub fn issuer(req: &Request) -> String {
    req.url.origin().ascii_serialization()
}

/// The resource a request path belongs to: `<origin>/mcp` for `/mcp…`,
/// else `<origin>/api/v1`.
#[must_use]
pub fn resource_of(req: &Request) -> String {
    format!("{}{}", issuer(req), resource_path(req.url.path()))
}

fn resource_path(path: &str) -> &'static str {
    if path == MCP_PATH || path.starts_with("/mcp/") {
        MCP_PATH
    } else {
        API_PATH
    }
}

/// The metadata URL of the resource of `req` (for `resource_metadata=`).
#[must_use]
pub fn metadata_url(req: &Request) -> String {
    format!("{}{PRM_PATH}{}", issuer(req), resource_path(req.url.path()))
}

/// The audience a `resource` parameter names, if this server owns it.
/// Missing → `<origin>/mcp`. Scheme and host case and a trailing slash are
/// ignored; anything else must match one of the two resources.
#[must_use]
pub fn audience(req: &Request, resource: Option<&str>) -> Option<String> {
    let origin = issuer(req);
    let Some(given) = resource.map(str::trim).filter(|r| !r.is_empty()) else {
        return Some(format!("{origin}{MCP_PATH}"));
    };
    let url = Url::parse(given).ok()?;
    if url.fragment().is_some() || url.query().is_some() {
        return None;
    }
    let path = url.path().trim_end_matches('/');
    let same_origin = url.origin().ascii_serialization() == origin;
    (same_origin && (path == MCP_PATH || path == API_PATH)).then(|| format!("{origin}{path}"))
}

/// The RFC 9728 document at `path` (`…/oauth-protected-resource`, `…/mcp`
/// or `…/api/v1`); `None` for another suffix. The root document describes
/// `/mcp`, which MCP clients fall back to.
#[must_use]
pub fn protected_resource(req: &Request, path: &str) -> Option<Value> {
    let suffix = path.strip_prefix(PRM_PATH)?;
    let (resource_path, name) = match suffix {
        "" | MCP_PATH => (MCP_PATH, "Bookmarks MCP server"),
        API_PATH => (API_PATH, "Bookmarks REST API"),
        _ => return None,
    };
    let origin = issuer(req);
    Some(json!({
        "resource": format!("{origin}{resource_path}"),
        "authorization_servers": [origin],
        "scopes_supported": ["read", "write"],
        "bearer_methods_supported": ["header"],
        "resource_name": name,
        "resource_documentation": format!("{origin}/api/v1/openapi.json"),
    }))
}

/// The RFC 8414 document.
#[must_use]
pub fn authorization_server(req: &Request) -> Value {
    let origin = issuer(req);
    let auth_methods = ["none", "client_secret_basic", "client_secret_post"];
    json!({
        "issuer": origin,
        "authorization_endpoint": format!("{origin}/oauth/authorize"),
        "token_endpoint": format!("{origin}/oauth/token"),
        "registration_endpoint": format!("{origin}/oauth/register"),
        "revocation_endpoint": format!("{origin}/oauth/revoke"),
        "scopes_supported": ["read", "write"],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": auth_methods,
        "revocation_endpoint_auth_methods_supported": auth_methods,
        "code_challenge_methods_supported": ["S256"],
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
        "service_documentation": format!("{origin}/api/v1/openapi.json"),
    })
}

/// `WWW-Authenticate` of a 401 (RFC 6750 §3, RFC 9728 §5.1). With
/// `invalid`, the request carried a token that was refused.
#[must_use]
pub fn challenge_401(req: &Request, invalid: bool) -> String {
    let mut value = format!("Bearer resource_metadata=\"{}\"", metadata_url(req));
    if invalid {
        value.push_str(", error=\"invalid_token\"");
    }
    value
}

/// `WWW-Authenticate` of a 403 for a token without the `write` scope.
#[must_use]
pub fn challenge_403(req: &Request) -> String {
    format!(
        "Bearer error=\"insufficient_scope\", scope=\"read write\", resource_metadata=\"{}\"",
        metadata_url(req)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(path: &str) -> Request {
        Request::new("GET", format!("https://b.test{path}").parse().unwrap())
    }

    #[test]
    fn audiences() {
        let r = req("/oauth/authorize");
        assert_eq!(audience(&r, None).as_deref(), Some("https://b.test/mcp"));
        assert_eq!(
            audience(&r, Some("HTTPS://B.TEST/mcp/")).as_deref(),
            Some("https://b.test/mcp")
        );
        assert_eq!(
            audience(&r, Some("https://b.test/api/v1")).as_deref(),
            Some("https://b.test/api/v1")
        );
        for bad in [
            "https://b.test",
            "https://evil.test/mcp",
            "https://b.test/mcp#x",
            "mcp",
        ] {
            assert_eq!(audience(&r, Some(bad)), None, "{bad}");
        }
        assert_eq!(resource_of(&req("/mcp")), "https://b.test/mcp");
        assert_eq!(
            resource_of(&req("/api/v1/bookmarks")),
            "https://b.test/api/v1"
        );
        assert_eq!(
            metadata_url(&req("/mcp")),
            "https://b.test/.well-known/oauth-protected-resource/mcp"
        );
    }
}

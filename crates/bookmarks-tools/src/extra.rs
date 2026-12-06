//! `/api/v1` routes that are not registry tools. They are listed here once
//! so the OpenAPI document describes them and the drift tests allow exactly
//! these (and nothing else) besides the tools.

use serde_json::{Value, json};

/// A documented `/api/v1` route that is not a tool.
#[derive(Debug, Clone, Copy)]
pub struct ExtraRoute {
    /// The HTTP method.
    pub method: &'static str,
    /// The path.
    pub path: &'static str,
    /// The OpenAPI `operationId`.
    pub operation_id: &'static str,
    /// The OpenAPI operation, from the origin.
    pub operation: fn() -> Value,
}

/// Every non-tool route of `/api/v1` (besides `openapi.json` itself).
pub static EXTRA_ROUTES: [ExtraRoute; 1] = [ExtraRoute {
    method: "GET",
    path: "/api/v1/token",
    operation_id: "get_token_info",
    operation: token_info,
}];

fn token_info() -> Value {
    json!({
        "operationId": "get_token_info",
        "summary": "Describe the caller's credential",
        "description": "What the credential of this request is and may do: a personal access token \
            (`personal`), an OAuth access token for this API (`oauth`) or the owner's browser session \
            (`session`), with its scope, name, expiry and (OAuth) audience. It never returns the \
            token or its hash. Without a valid credential: 401 with a WWW-Authenticate challenge. \
            The bookmarks CLI uses it for `status` and `login`. Not an agent tool.",
        "tags": ["auth"],
        "x-scope": "read",
        "security": [{ "owner": [] }],
        "responses": {
            "200": {
                "description": "Success.",
                "content": { "application/json": { "schema": {
                    "type": "object",
                    "required": ["success", "data"],
                    "properties": {
                        "success": { "const": true },
                        "data": {
                            "type": "object",
                            "required": ["kind", "scope"],
                            "properties": {
                                "kind": { "enum": ["personal", "oauth", "session"] },
                                "scope": { "enum": ["read", "write"] },
                                "name": { "type": "string", "description": "Token name, or the OAuth client's name." },
                                "expires_at": { "type": "string", "format": "date-time", "description": "Absent: never expires." },
                                "resource": { "type": "string", "description": "Audience of an OAuth token." },
                            },
                        },
                    },
                } } },
            },
            "401": { "$ref": "#/components/responses/Error" },
            "429": { "$ref": "#/components/responses/Error" },
            "500": { "$ref": "#/components/responses/Error" },
        },
    })
}

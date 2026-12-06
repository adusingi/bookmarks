//! The OpenAPI 3.1 document of `/api/v1`, generated from the registry.

use schemars::SchemaGenerator;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};

use crate::TOOLS;
use crate::def::{ParamKind, RestInput, RestOutput, Scope, ToolDef};
use crate::error::ErrorBody;
use crate::extra::EXTRA_ROUTES;
use crate::schema::schema_settings;

const DESCRIPTION: &str = "Bookmarks: a personal board of saved links, for people and agents. \
    Read tools are public; write tools need the owner's bearer token. Every JSON response is an \
    envelope: {\"success\": true, \"data\": …} or {\"success\": false, \"error\": {\"code\", \
    \"message\"}}. Calls are rate limited per client (HTTP 429, code rate_limited).";

/// The OpenAPI 3.1 document, with `origin` as the server URL.
#[must_use]
pub fn openapi(origin: &str) -> Value {
    let settings = schema_settings(SchemaSettings::draft2020_12()).with(|s| {
        s.definitions_path = "/components/schemas".into();
        s.meta_schema = None;
    });
    let mut generator = SchemaGenerator::new(settings);
    let mut paths = Map::new();
    for tool in &TOOLS {
        let method = tool.rest.method.as_str().to_ascii_lowercase();
        let op = operation(tool, &mut generator);
        let entry = paths
            .entry(tool.rest.path.to_owned())
            .or_insert_with(|| json!({}));
        entry[method] = op;
    }
    for route in &EXTRA_ROUTES {
        let entry = paths
            .entry(route.path.to_owned())
            .or_insert_with(|| json!({}));
        entry[route.method.to_ascii_lowercase()] = (route.operation)();
    }
    let error_body = generator.subschema_for::<ErrorBody>();
    let mut schemas = generator.take_definitions(true);
    schemas.insert(
        "ErrorEnvelope".into(),
        json!({
            "type": "object",
            "required": ["success", "error"],
            "properties": { "success": { "const": false }, "error": error_body },
        }),
    );
    json!({
        "openapi": "3.1.0",
        "info": { "title": "Bookmarks API", "version": "1.0.0", "description": DESCRIPTION },
        "servers": [{ "url": origin }],
        "paths": paths,
        "components": {
            "schemas": schemas,
            "responses": { "Error": error_response() },
            "securitySchemes": {
                "owner": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "The owner's token. Write tools only.",
                },
            },
        },
    })
}

/// The schema of a path or query parameter.
pub(crate) fn param_schema(kind: ParamKind) -> Value {
    match kind {
        ParamKind::Text | ParamKind::IdOrSlug => json!({ "type": "string" }),
        ParamKind::Integer => json!({ "type": "integer", "minimum": 0 }),
    }
}

fn operation(tool: &ToolDef, generator: &mut SchemaGenerator) -> Value {
    let output = tool.output_schema_in(generator);
    let envelope = json!({ "schema": {
        "type": "object",
        "required": ["success", "data"],
        "properties": { "success": { "const": true }, "data": output },
    } });
    let success = match tool.rest.output {
        RestOutput::Zip => json!({
            "description": "The bundle as a zip file; with `Accept: application/json`, the files as JSON.",
            "content": {
                "application/zip": { "schema": { "type": "string", "contentMediaType": "application/zip" } },
                "application/json": envelope,
            },
        }),
        RestOutput::Json | RestOutput::JsonCreated => json!({
            "description": "Success.",
            "content": { "application/json": envelope },
        }),
    };
    let error = json!({ "$ref": "#/components/responses/Error" });
    let mut responses = json!({ "200": success });
    if tool.rest.output == RestOutput::JsonCreated {
        responses["201"] = responses["200"].clone();
    }
    let mut codes = vec!["400", "404", "429", "500"];
    if tool.scope == Scope::Write {
        codes.extend(["401", "403", "409", "413"]);
    }
    for code in codes {
        responses[code] = error.clone();
    }
    let mut op = json!({
        "operationId": tool.name,
        "summary": tool.title,
        "description": tool.description,
        "tags": [tool.tags.first().copied().unwrap_or("bookmarks")],
        "x-scope": tool.scope.as_str(),
        "responses": responses,
    });
    if tool.scope == Scope::Write {
        op["security"] = json!([{ "owner": [] }]);
    }
    let mut params: Vec<Value> = tool
        .rest
        .path_params
        .iter()
        .map(|p| {
            json!({ "name": p.name, "in": "path", "required": true, "description": p.description,
                    "schema": param_schema(p.kind), "example": p.example })
        })
        .collect();
    match tool.rest.input {
        RestInput::JsonBody => {
            let input = body_schema(tool, generator);
            op["requestBody"] = json!({
                "required": true,
                "content": { "application/json": { "schema": input } },
            });
        }
        RestInput::Query(query) => params.extend(query.iter().map(|p| {
            json!({ "name": p.name, "in": "query", "required": p.required,
                    "description": p.description, "schema": param_schema(p.kind),
                    "example": p.example })
        })),
    }
    if !params.is_empty() {
        op["parameters"] = Value::Array(params);
    }
    op
}

/// The request body schema. Path parameters (`id`) come from the path, so
/// they are taken out of the body schema (it is inlined for that: the body
/// inputs have no `$defs`, a test checks it).
fn body_schema(tool: &ToolDef, generator: &mut SchemaGenerator) -> Value {
    if tool.rest.path_params.is_empty() {
        return tool.input_schema_in(generator).to_value();
    }
    body_schema_root(tool)
}

/// The tool's input schema without its path parameters: a self-contained
/// root schema (`$defs` inside, no `$schema`). The REST request body.
pub(crate) fn body_schema_root(tool: &ToolDef) -> Value {
    let mut schema = tool.input_schema().to_value();
    if let Some(obj) = schema.as_object_mut() {
        obj.remove("$schema");
        for param in tool.rest.path_params {
            if let Some(props) = obj.get_mut("properties").and_then(Value::as_object_mut) {
                props.remove(param.name);
            }
            if let Some(required) = obj.get_mut("required").and_then(Value::as_array_mut) {
                required.retain(|r| r != param.name);
            }
        }
    }
    schema
}

fn error_response() -> Value {
    json!({
        "description": "Failure. error.code is stable: invalid_json, invalid_request, invalid_url, \
            unsupported_url_scheme, title_too_long (and the other bookmarks-core validation codes), \
            unauthorized, csrf_invalid, not_found, conflict, method_not_allowed, payload_too_large, rate_limited \
            or internal_error.",
        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ErrorEnvelope" } } },
    })
}

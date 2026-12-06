//! A tool's input fields as command-line arguments, and back.
//!
//! The fields come from the registry: the path parameters and query
//! parameters of the REST binding, and for a JSON body the properties of
//! the input schema. Nothing here names a tool.

use bookmarks_tools::{ParamKind, RestInput, ToolDef};
use clap::{Arg, ArgAction, ArgMatches, value_parser};
use serde_json::Value;

use crate::error::CliError;
use crate::spec::{CommandSpec, Kind, arg_name, kebab};

/// Where a field goes in the HTTP request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loc {
    /// A `{name}` segment of the path.
    Path,
    /// A query parameter.
    Query,
    /// A property of the JSON body.
    Body,
}

/// The value type of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Text, sent as is.
    Text,
    /// A whole number.
    Integer,
    /// A path segment: a numeric id or a slug.
    IdOrSlug,
    /// `true` or `false`.
    Bool,
    /// Anything else (objects, arrays): given as JSON text.
    Json,
}

/// One input field of a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The name in the tool input (and in the path or query).
    pub name: String,
    /// What it means (from the registry).
    pub help: String,
    /// Its type.
    pub kind: FieldKind,
    /// True when the call fails without it.
    pub required: bool,
    /// Where it goes.
    pub loc: Loc,
}

/// Every input field of `tool`: path parameters, then query parameters or
/// the input schema's properties (in schema order).
pub fn fields(tool: &ToolDef) -> Vec<Field> {
    let mut out: Vec<Field> = tool
        .rest
        .path_params
        .iter()
        .map(|p| Field {
            name: p.name.to_owned(),
            help: p.description.to_owned(),
            kind: param_kind(p.kind),
            required: true,
            loc: Loc::Path,
        })
        .collect();
    match tool.rest.input {
        RestInput::Query(params) => out.extend(params.iter().map(|p| Field {
            name: p.name.to_owned(),
            help: p.description.to_owned(),
            kind: param_kind(p.kind),
            required: p.required,
            loc: Loc::Query,
        })),
        RestInput::JsonBody => {
            let schema = tool.input_schema();
            let schema = schema.as_value();
            let required: Vec<&str> = schema["required"]
                .as_array()
                .map(|r| r.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            if let Some(props) = schema["properties"].as_object() {
                for (name, prop) in props {
                    if out.iter().any(|f| &f.name == name) {
                        continue;
                    }
                    out.push(Field {
                        name: name.clone(),
                        help: prop["description"].as_str().unwrap_or_default().to_owned(),
                        kind: schema_kind(&prop["type"]),
                        required: required.contains(&name.as_str()),
                        loc: Loc::Body,
                    });
                }
            }
        }
    }
    out
}

const fn param_kind(kind: ParamKind) -> FieldKind {
    match kind {
        ParamKind::Text => FieldKind::Text,
        ParamKind::Integer => FieldKind::Integer,
        ParamKind::IdOrSlug => FieldKind::IdOrSlug,
    }
}

/// The kind of a JSON Schema `type` (`"string"` or `["string", "null"]`).
fn schema_kind(ty: &Value) -> FieldKind {
    let main = match ty {
        Value::String(s) => Some(s.as_str()),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .find(|t| *t != "null"),
        _ => None,
    };
    match main {
        Some("string") => FieldKind::Text,
        Some("integer") => FieldKind::Integer,
        Some("boolean") => FieldKind::Bool,
        _ => FieldKind::Json,
    }
}

/// True when `field` is a positional value of the command.
pub fn is_positional(spec: &CommandSpec, field: &Field) -> bool {
    field.loc == Loc::Path || spec.positionals.contains(&field.name.as_str())
}

/// The clap arguments of a tool command.
pub fn clap_args(spec: &CommandSpec, fields: &[Field]) -> Vec<Arg> {
    let mut args = Vec::new();
    let ordered = fields.iter().filter(|f| f.loc == Loc::Path).chain(
        spec.positionals
            .iter()
            .filter_map(|p| fields.iter().find(|f| f.name == *p && f.loc != Loc::Path)),
    );
    for (index, field) in (1..).zip(ordered) {
        let name = arg_name(spec, &field.name);
        let mut arg = typed(Arg::new(field.name.clone()), field.kind)
            .value_name(name.to_uppercase().replace('-', "_"))
            .help(one_line(&field.help))
            .index(index);
        arg = if spec.kind == Kind::Save && field.name == "url" {
            arg.num_args(0..)
                .help("One or more absolute http(s) URLs. None, or `-`: one URL per line on stdin.")
        } else {
            arg.required(field.required)
        };
        args.push(arg);
    }
    for field in fields.iter().filter(|f| !is_positional(spec, f)) {
        let name = arg_name(spec, &field.name);
        let mut arg = typed(Arg::new(field.name.clone()), field.kind)
            .long(name.clone())
            .value_name(name.to_uppercase().replace('-', "_"))
            .help(one_line(&field.help))
            .required(field.required);
        let kebab = kebab(&field.name);
        if kebab != name {
            arg = arg.alias(kebab);
        }
        args.push(arg);
        if spec.clearable.contains(&field.name.as_str()) {
            args.push(
                Arg::new(clear_id(&field.name))
                    .long(format!("clear-{name}"))
                    .action(ArgAction::SetTrue)
                    .conflicts_with(field.name.clone())
                    .help(format!("Clear the {name} (sends null)")),
            );
        }
    }
    args
}

fn clear_id(field: &str) -> String {
    format!("clear-{field}")
}

fn typed(arg: Arg, kind: FieldKind) -> Arg {
    match kind {
        FieldKind::Integer => arg.value_parser(value_parser!(u64)),
        FieldKind::Bool => arg.value_parser(value_parser!(bool)),
        FieldKind::Text | FieldKind::IdOrSlug | FieldKind::Json => arg,
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The values given on the command line, as tool input JSON values.
///
/// For a [`Kind::Save`] command, `url` is left out (see [`urls`]).
///
/// # Errors
/// `usage_error` when a JSON-typed value is not valid JSON.
pub fn values(
    spec: &CommandSpec,
    fields: &[Field],
    m: &ArgMatches,
) -> Result<Vec<(Field, Value)>, CliError> {
    let mut out = Vec::new();
    for field in fields {
        if spec.kind == Kind::Save && field.name == "url" {
            continue;
        }
        if spec.clearable.contains(&field.name.as_str()) && m.get_flag(&clear_id(&field.name)) {
            out.push((field.clone(), Value::Null));
            continue;
        }
        let value = match field.kind {
            FieldKind::Integer => m.get_one::<u64>(&field.name).map(|n| Value::from(*n)),
            FieldKind::Bool => m.get_one::<bool>(&field.name).map(|b| Value::Bool(*b)),
            FieldKind::Text | FieldKind::IdOrSlug => m
                .get_one::<String>(&field.name)
                .map(|s| Value::String(s.clone())),
            FieldKind::Json => match m.get_one::<String>(&field.name) {
                Some(raw) => Some(serde_json::from_str(raw).map_err(|e| {
                    CliError::usage(format!(
                        "--{} is not valid JSON: {e}",
                        arg_name(spec, &field.name)
                    ))
                })?),
                None => None,
            },
        };
        if let Some(value) = value {
            out.push((field.clone(), value));
        }
    }
    Ok(out)
}

/// The URLs of a `save` command as given (may be empty, or `["-"]`).
pub fn urls(m: &ArgMatches) -> Vec<String> {
    m.get_many::<String>("url")
        .map(|v| v.cloned().collect())
        .unwrap_or_default()
}

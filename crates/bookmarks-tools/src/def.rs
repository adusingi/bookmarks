//! The [`Tool`] trait and its type-erased form, [`ToolDef`].

use std::future::Future;
use std::pin::Pin;

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::backend::Backend;
use crate::error::ToolError;

/// A tool call in progress: a boxed, single-threaded future of the output
/// JSON, serialized once in struct field order.
pub type ToolFuture<'a> = Pin<Box<dyn Future<Output = Result<Box<RawValue>, ToolError>> + 'a>>;

/// Who may call a tool (map decision D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Anyone: reads of the public board.
    Public,
    /// The owner only (a session, a personal access token or MCP OAuth).
    Write,
}

impl Scope {
    /// `public` or `write`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Write => "write",
        }
    }
}

/// HTTP methods of REST bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GET`
    Get,
    /// `POST`
    Post,
    /// `PATCH`
    Patch,
    /// `DELETE`
    Delete,
}

impl Method {
    /// The method name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// The JSON type a path or query parameter becomes in the tool input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    /// A string, as sent.
    Text,
    /// A non-negative integer; anything else is a 400.
    Integer,
    /// A path segment that is an `id` when it is all digits, else a `slug`.
    IdOrSlug,
}

/// One path or query parameter of a REST binding.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    /// Parameter name; also the tool input field (except [`ParamKind::IdOrSlug`]).
    pub name: &'static str,
    /// What it means, for agents.
    pub description: &'static str,
    /// True when the call fails without it.
    pub required: bool,
    /// How it maps to the input JSON.
    pub kind: ParamKind,
    /// An example value.
    pub example: &'static str,
}

/// Where a REST call's tool input comes from, besides the path parameters.
#[derive(Debug, Clone, Copy)]
pub enum RestInput {
    /// Query parameters (`GET`, `DELETE`).
    Query(&'static [Param]),
    /// The JSON request body.
    JsonBody,
}

/// How a REST call's result is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestOutput {
    /// `{ "success": true, "data": … }`, status 200.
    Json,
    /// Like [`RestOutput::Json`], but status 201 when `data.created` is true.
    JsonCreated,
    /// An `application/zip` file of an [`crate::OkfBundle`].
    Zip,
}

/// The REST binding of a tool.
#[derive(Debug, Clone, Copy)]
pub struct Rest {
    /// The method.
    pub method: Method,
    /// The path template, for example `/api/v1/bookmarks/{id}`.
    pub path: &'static str,
    /// The `{name}` segments of [`Rest::path`].
    pub path_params: &'static [Param],
    /// Query or body.
    pub input: RestInput,
    /// Envelope or file.
    pub output: RestOutput,
}

/// What a call does to the world: the MCP tool annotation hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    /// Changes nothing (MCP `readOnlyHint`).
    pub read_only: bool,
    /// May remove or overwrite data (MCP `destructiveHint`).
    pub destructive: bool,
    /// Repeating the same call changes nothing more (MCP `idempotentHint`).
    pub idempotent: bool,
    /// Reaches services outside Bookmarks (MCP `openWorldHint`).
    pub open_world: bool,
}

impl Effects {
    /// A read of stored data.
    pub const READ: Self = Self {
        read_only: true,
        destructive: false,
        idempotent: true,
        open_world: false,
    };
    /// A write that adds or changes one record.
    pub const WRITE: Self = Self {
        read_only: false,
        destructive: false,
        idempotent: false,
        open_world: false,
    };
}

/// One agent-facing tool, defined once.
pub trait Tool {
    /// Snake-case name, for example `save_bookmark`.
    const NAME: &'static str;
    /// Short human title.
    const TITLE: &'static str;
    /// What the tool does and when to use it, written for an agent.
    const DESCRIPTION: &'static str;
    /// Who may call it.
    const SCOPE: Scope;
    /// How the REST API exposes it.
    const REST: Rest;
    /// What a call does to the world.
    const EFFECTS: Effects;
    /// Keywords (UTCP tags, A2A skill tags).
    const TAGS: &'static [&'static str];
    /// A valid input, as JSON. Tests check that it parses as [`Tool::Input`].
    const EXAMPLE: &'static str;
    /// The arguments.
    type Input: DeserializeOwned + JsonSchema;
    /// The result.
    type Output: Serialize + JsonSchema;

    /// Run the tool on parsed input.
    fn call(
        backend: &dyn Backend,
        input: Self::Input,
    ) -> impl Future<Output = Result<Self::Output, ToolError>>;
}

/// A tool with its types erased, so every tool fits in one list.
#[derive(Debug, Clone, Copy)]
pub struct ToolDef {
    /// See [`Tool::NAME`].
    pub name: &'static str,
    /// See [`Tool::TITLE`].
    pub title: &'static str,
    /// See [`Tool::DESCRIPTION`].
    pub description: &'static str,
    /// See [`Tool::SCOPE`].
    pub scope: Scope,
    /// See [`Tool::REST`].
    pub rest: Rest,
    /// See [`Tool::EFFECTS`].
    pub effects: Effects,
    /// See [`Tool::TAGS`].
    pub tags: &'static [&'static str],
    /// See [`Tool::EXAMPLE`].
    pub example: &'static str,
    input: fn(&mut SchemaGenerator) -> Schema,
    output: fn(&mut SchemaGenerator) -> Schema,
    input_root: fn() -> Schema,
    output_root: fn() -> Schema,
    call: for<'a> fn(&'a dyn Backend, Value) -> ToolFuture<'a>,
}

impl ToolDef {
    /// Erase tool `T`.
    #[must_use]
    pub const fn of<T: Tool>() -> Self {
        Self {
            name: T::NAME,
            title: T::TITLE,
            description: T::DESCRIPTION,
            scope: T::SCOPE,
            rest: T::REST,
            effects: T::EFFECTS,
            tags: T::TAGS,
            example: T::EXAMPLE,
            input: SchemaGenerator::subschema_for::<T::Input>,
            output: SchemaGenerator::subschema_for::<T::Output>,
            input_root: root_schema::<T::Input>,
            output_root: root_schema::<T::Output>,
            call: call_erased::<T>,
        }
    }

    /// The input schema, self-contained (JSON Schema 2020-12, `$defs` inside).
    #[must_use]
    pub fn input_schema(&self) -> Schema {
        (self.input_root)()
    }

    /// The output schema, self-contained.
    #[must_use]
    pub fn output_schema(&self) -> Schema {
        (self.output_root)()
    }

    /// The input schema from a shared generator (OpenAPI components).
    pub fn input_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.input)(generator)
    }

    /// The output schema from a shared generator.
    pub fn output_schema_in(&self, generator: &mut SchemaGenerator) -> Schema {
        (self.output)(generator)
    }

    /// [`ToolDef::example`] as JSON.
    #[must_use]
    pub fn example_input(&self) -> Value {
        serde_json::from_str(self.example).unwrap_or(Value::Null)
    }

    /// Parse `input` as the tool's input type and run it on `backend`.
    ///
    /// # Errors
    /// 400 `invalid_request` when `input` does not match the input type;
    /// otherwise whatever the backend returns.
    pub fn call<'a>(&self, backend: &'a dyn Backend, input: Value) -> ToolFuture<'a> {
        (self.call)(backend, input)
    }
}

fn call_erased<T: Tool>(backend: &dyn Backend, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: T::Input = serde_json::from_value(input)
            .map_err(|e| ToolError::invalid(format!("Invalid input: {e}")))?;
        let output = T::call(backend, input).await?;
        serde_json::value::to_raw_value(&output).map_err(|_| ToolError::internal())
    })
}

fn root_schema<T: JsonSchema>() -> Schema {
    SchemaGenerator::new(schema_settings(SchemaSettings::draft2020_12()))
        .into_root_schema_for::<T>()
}

/// `base` plus the rules every agent-facing schema follows.
#[must_use]
pub fn schema_settings(base: SchemaSettings) -> SchemaSettings {
    base.with_transform(portable)
}

/// Make schemars output portable across agent clients: number formats that
/// are not JSON Schema formats (`int64`, `uint32`, …) are dropped; the
/// `minimum`/`maximum` keywords carry the limits.
fn portable(schema: &mut Schema) {
    if let Some(obj) = schema.as_object_mut() {
        let numeric = |f: &str| f == "double" || f.trim_start_matches('u').starts_with("int");
        if obj
            .get("format")
            .and_then(Value::as_str)
            .is_some_and(numeric)
        {
            obj.remove("format");
        }
    }
    schemars::transform::transform_subschemas(&mut portable, schema);
}

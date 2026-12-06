//! JSON Schema generation rules for every agent-facing schema.

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde_json::Value;

pub(crate) fn root_schema<T: JsonSchema>() -> Schema {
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
/// `minimum`/`maximum` keywords carry the limits. `"default": null` (what
/// an optional field defaults to anyway) is dropped too: the TypeScript UTCP
/// client refuses `null` values in a manual.
fn portable(schema: &mut Schema) {
    if let Some(obj) = schema.as_object_mut() {
        if obj.get("default").is_some_and(Value::is_null) {
            obj.remove("default");
        }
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

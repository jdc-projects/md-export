use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::Value;

use crate::{DesignFile, Manifest, Message, RenderRequest, RenderResponse, Request, Response};

/// The name and JSON Schema of the manifest and of each message.
#[must_use]
pub fn schemas() -> [(&'static str, Value); 6] {
    [
        ("design", without_null(read_by_core::<DesignFile>())),
        ("manifest", without_null(read_by_core::<Manifest>())),
        ("transform-request", sent_by_core::<Request>("transform")),
        ("transform-response", read_by_core::<Response>()),
        ("render-request", sent_by_core::<RenderRequest>("render")),
        ("render-response", read_by_core::<RenderResponse>()),
    ]
}

fn read_by_core<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().for_deserialize();
    settings.into_generator().into_root_schema_for::<T>().into()
}

fn sent_by_core<T: JsonSchema>(kind: &str) -> Value {
    let settings = SchemaSettings::draft2020_12().for_serialize();
    let generator = settings.into_generator();
    let mut schema: Value = generator.into_root_schema_for::<Message<'_, T>>().into();
    let own: Value = SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .into();
    for name in ["title", "description"] {
        schema[name] = own[name].clone();
    }
    schema["properties"]["kind"] = serde_json::json!({ "const": kind });
    schema
}

/// A config or manifest leaves out what it does not set, as an empty value is an error there.
fn without_null(mut schema: Value) -> Value {
    if let Some(types) = schema.get_mut("type").and_then(Value::as_array_mut) {
        types.retain(|name| name != "null");
        if let [only] = &types[..] {
            schema["type"] = only.clone();
        }
    }
    if let Some(choices) = schema.get_mut("anyOf").and_then(Value::as_array_mut) {
        choices.retain(|choice| choice["type"] != "null");
    }
    match schema {
        Value::Object(inside) => {
            let inside = inside.into_iter();
            inside
                .map(|(name, value)| (name, without_null(value)))
                .collect()
        }
        Value::Array(inside) => inside.into_iter().map(without_null).collect(),
        other => other,
    }
}

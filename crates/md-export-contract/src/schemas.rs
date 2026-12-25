use schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::Value;

use crate::{Manifest, Message, RenderRequest, RenderResponse, Request, Response};

/// The name and JSON Schema of the manifest and of each message.
#[must_use]
pub fn schemas() -> [(&'static str, Value); 5] {
    [
        ("manifest", read_by_core::<Manifest>()),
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
    schema["properties"]["kind"] = serde_json::json!({ "const": kind });
    schema
}

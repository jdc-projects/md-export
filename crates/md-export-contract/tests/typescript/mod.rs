//! Writes the JSON Schemas as TypeScript, for our own plugins. It knows only what the schemas use, and fails on the rest.
use serde_json::Value;

/// A type for the schema itself, named by its title, and one for each of its definitions.
pub(crate) fn module(schema: &Value) -> String {
    let definitions = schema.get("$defs").and_then(Value::as_object);
    let own = (schema["title"].as_str().unwrap(), schema);
    let inside = definitions.into_iter().flatten();
    let types = std::iter::once(own).chain(inside.map(|(name, schema)| (name.as_str(), schema)));
    let types = types.map(|(name, schema)| {
        let about = comment(schema, "");
        format!("\n{about}export type {name} = {};\n", type_of(schema, ""))
    });
    let made = "// Made from the JSON Schema of the same name, by `mise run approve`.\n";
    made.to_owned() + &types.collect::<String>()
}

fn comment(schema: &Value, indent: &str) -> String {
    let Some(description) = schema["description"].as_str() else {
        return String::new();
    };
    let lines = description.replace('\n', &format!("\n{indent} * "));
    format!("{indent}/** {lines} */\n")
}

fn type_of(schema: &Value, indent: &str) -> String {
    let has = |key| schema.get(key).is_some();
    let mut parts = Vec::new();
    for (key, value) in schema.as_object().unwrap() {
        match key.as_str() {
            "$ref" => parts.push(value.as_str().unwrap().replace("#/$defs/", "")),
            "const" => parts.push(value.to_string()),
            "enum" => parts.push(union(value, ToString::to_string)),
            "oneOf" | "anyOf" => parts.push(union(value, |choice| type_of(choice, indent))),
            "type" if has("const") || has("enum") => {}
            "type" if value.is_array() => {
                parts.push(union(value, |one| named(one, schema, indent)));
            }
            "type" => parts.push(named(value, schema, indent)),
            // Read with another key, or more than a type can say.
            "$defs"
            | "$schema"
            | "additionalProperties"
            | "contentEncoding"
            | "default"
            | "description"
            | "format"
            | "items"
            | "maximum"
            | "minimum"
            | "pattern"
            | "properties"
            | "required"
            | "title" => {}
            _ => panic!("no TypeScript for {key}"),
        }
    }
    match &parts[..] {
        [] => "unknown".into(),
        [only] => only.clone(),
        _ => format!("({})", parts.join(") & (")),
    }
}

fn union(choices: &Value, write: impl Fn(&Value) -> String) -> String {
    let choices: Vec<_> = choices.as_array().unwrap().iter().map(write).collect();
    choices.join(" | ")
}

fn named(name: &Value, schema: &Value, indent: &str) -> String {
    match name.as_str().unwrap() {
        "array" => format!("Array<{}>", type_of(&schema["items"], indent)),
        "integer" | "number" => "number".into(),
        "object" => object(schema, indent),
        name @ ("boolean" | "null" | "string") => name.into(),
        name => panic!("no TypeScript for {name}"),
    }
}

fn object(schema: &Value, indent: &str) -> String {
    let Some(properties) = schema["properties"].as_object() else {
        let value = match &schema["additionalProperties"] {
            Value::Bool(true) => "unknown".into(),
            value => type_of(value, indent),
        };
        return format!("Record<string, {value}>");
    };
    let required = schema["required"].as_array();
    let inside = format!("{indent}  ");
    let properties = properties.iter().map(|(name, schema)| {
        let is_required = required.is_some_and(|names| names.iter().any(|one| one == name));
        let mark = if is_required { "" } else { "?" };
        let about = comment(schema, &inside);
        format!(
            "{about}{inside}{name}{mark}: {};\n",
            type_of(schema, &inside)
        )
    });
    format!("{{\n{}{indent}}}", properties.collect::<String>())
}

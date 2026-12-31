//! Reads settings, and puts them over others.

use std::{collections::BTreeMap, path::Path};

use md_export_contract::Manifest;
use serde_json::{Map, Value};

use super::{
    Installed,
    programs::{is_added, plugins},
};
use crate::{
    Error, OnError, SettingsFormat,
    format::{Shown, check_filled, join},
    program::Program,
    variables,
};

pub(crate) type Table = Map<String, Value>;
const VERSION: i64 = 1;
const TIMEOUT: &str = "60s";

pub(crate) fn wrong(key: &str, message: impl Into<String>) -> Error {
    Error::Config {
        key: key.into(),
        message: message.into(),
    }
}

/// Reads the settings of a config, of a version this can use and with no empty value.
pub(crate) fn read(text: &str, format: SettingsFormat) -> Result<Table, Error> {
    let mut given = format.read(text)?;
    if format == SettingsFormat::Yaml {
        variables::keep_numbers(&mut given, text);
    }
    // First, as nothing else can be judged without it.
    match given.get("version") {
        Some(version) if version.as_i64() == Some(VERSION) => {
            check_filled(&given, "")?;
            Ok(given)
        }
        Some(other) => Err(wrong(
            "version",
            format!("{:.20} is not supported, only {VERSION}", other.to_string()),
        )),
        None => Err(wrong(
            "version",
            format!("missing; add `{}`", format.line("version", &VERSION.into())),
        )),
    }
}

pub(crate) fn read_on_error(value: &Value, key: &str) -> Result<OnError, Error> {
    match value.as_str() {
        Some("fail") => Ok(OnError::Fail),
        Some("warn") => Ok(OnError::Warn),
        _ => Err(wrong(key, "must be \"fail\" or \"warn\"")),
    }
}

/// The default config, without the plugins that `given` replaces.
pub(super) fn base_for(given: &Table, installed: &Installed) -> Table {
    let mut base = installed.settings.clone();
    for (name, plugin) in plugins(given) {
        if is_added(plugin)
            && let Some(plugins) = base.get_mut("plugins").and_then(Value::as_object_mut)
        {
            plugins.shift_remove(name);
        }
    }
    base
}

/// Has a config and its jobs all look as they are asked to, if they are. Gives where the path of the design starts.
pub(super) fn replace_design<'a>(
    given: &mut Table,
    installed: &Installed,
    folder: &'a Path,
) -> &'a Path {
    let Some(design) = &installed.design else {
        return folder;
    };
    given.insert("design".into(), design.clone());
    let jobs = given.get_mut("jobs").and_then(Value::as_object_mut);
    for job in jobs.into_iter().flat_map(Map::values_mut) {
        if let Some(job) = job.as_object_mut() {
            job.shift_remove("design");
        }
    }
    Path::new("")
}

pub(super) fn merge_all(
    programs: &BTreeMap<String, Program>,
    base: Table,
    mut given: Table,
) -> Result<Table, Error> {
    // They can be of two types, and a default is only of one.
    let of_two = ["design", "picture_resolution"].map(|name| (name, given.shift_remove(name)));
    let mut settings = merge(&defaults(programs), put_over(base, given), "")?;
    for (name, value) in of_two {
        if let Some(value) = value {
            settings[name] = value;
        }
    }
    Ok(settings)
}

/// Everything a config may hold. What has no default is null.
fn defaults(programs: &BTreeMap<String, Program>) -> Table {
    let plugins = programs.iter().map(|(name, Program { manifest, .. })| {
        let timeout = manifest.timeout.as_deref().unwrap_or(TIMEOUT);
        let plugin = Table::from_iter([
            ("path".into(), "".into()),
            ("git".into(), "".into()),
            ("ref".into(), "".into()),
            ("enabled".into(), manifest.enabled.into()),
            ("options".into(), default_options(manifest).into()),
            ("priority".into(), manifest.priority.into()),
            ("timeout".into(), timeout.into()),
        ]);
        (name.clone(), Value::from(plugin))
    });
    Table::from_iter([
        ("version".into(), VERSION.into()),
        ("on_error".into(), "fail".into()),
        ("picture_resolution".into(), 300.into()),
        ("design".into(), "plain".into()),
        ("fonts".into(), Value::Array(vec![])),
        ("variables".into(), Table::new().into()),
        ("plugins".into(), plugins.collect::<Table>().into()),
        ("jobs".into(), Table::new().into()),
        ("upgrade_check".into(), true.into()),
    ])
}

/// Every option of a plugin, with null for what has no default.
pub(crate) fn default_options(manifest: &Manifest) -> Table {
    let mut options = manifest.defaults.clone();
    for option in &manifest.required {
        options.entry(option).or_insert(Value::Null);
    }
    options
}

/// Tables combine; anything else in `upper` replaces what was there.
pub(crate) fn put_over(mut lower: Table, upper: Table) -> Table {
    for (name, value) in upper {
        match (lower.get_mut(&name), value) {
            (Some(Value::Object(lower)), Value::Object(upper)) => {
                *lower = put_over(std::mem::take(lower), upper);
            }
            (_, value) => _ = lower.insert(name, value),
        }
    }
    lower
}

/// Puts what was given over the defaults, which say what there is and of what type.
pub(crate) fn merge(defaults: &Table, given: Table, at: &str) -> Result<Table, Error> {
    let mut merged = defaults.clone();
    for (name, value) in given {
        let key = join(at, &name);
        let Some(current) = merged.get_mut(&name) else {
            let known: Vec<_> = defaults.keys().map(String::as_str).collect();
            let message = format!("unknown; expected one of: {}", known.join(", "));
            return Err(wrong(&key, message));
        };
        *current = match (&*current, value) {
            // One that is empty by default accepts anything.
            (Value::Object(defaults), Value::Object(value)) if !defaults.is_empty() => {
                merge(defaults, value, &key)?.into()
            }
            (default, value) if default.is_null() || kind(default) == kind(&value) => value,
            (default, value) => {
                let message = format!("expected {}, not {}", kind(default), kind(&value));
                return Err(wrong(&key, message));
            }
        };
    }
    Ok(merged)
}

pub(crate) fn kind(value: &Value) -> &'static str {
    match value {
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Bool(_) => "true or false",
        Value::Array(_) => "an array",
        Value::Object(_) => "a table",
        Value::Null => "nothing",
    }
}

pub(super) fn flatten<'a>(
    table: &'a Table,
    given: Option<&Table>,
    file: &'a str,
    at: &[&'a str],
    found: &mut Vec<Shown<'a>>,
) {
    for (name, value) in table {
        let path = [at, &[name]].concat();
        let given = given.and_then(|given| given.get(name));
        match value.as_object().filter(|inside| !inside.is_empty()) {
            Some(inside) => {
                let given = given.and_then(Value::as_object);
                flatten(inside, given, file, &path, found);
            }
            None => found.push(Shown {
                path,
                value,
                origin: given.map_or("default", |_| file),
                is_comment: false,
            }),
        }
    }
}

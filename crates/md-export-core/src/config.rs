//! Reads the config file. Knows which plugins are built in, but not what any of their options mean.

use std::{collections::BTreeSet, time::Duration};

use jiff::SignedDuration;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::{
    Error, OnError, SettingsFormat, Transform,
    format::{check_filled, join},
    mermaid::{self, Mermaid},
    pdf,
};

type Table = Map<String, Value>;

const VERSION: i64 = 1;
const TIMEOUT: Duration = Duration::from_mins(1);
const LONGEST_TIMEOUT: Duration = Duration::from_hours(24);

struct BuiltIn {
    manifest: &'static str,
    /// `None` for a renderer.
    transform: Option<fn(Duration) -> Box<dyn Transform>>,
}

const BUILT_IN: [BuiltIn; 2] = [
    BuiltIn {
        manifest: mermaid::MANIFEST,
        transform: Some(|timeout| Box::new(Mermaid::new(timeout))),
    },
    BuiltIn {
        manifest: pdf::MANIFEST,
        transform: None,
    },
];

#[derive(Deserialize)]
struct Manifest {
    name: String,
    defaults: Table,
}

/// What a config may do, depending on who chose it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Only change how built-in plugins behave, as for a config that was merely found.
    BuiltIn,
    /// Also run external plugins, for a config the user named.
    External,
}

/// How to convert a document: the user's config over the defaults.
#[derive(Clone, Debug)]
pub struct Config {
    format: SettingsFormat,
    /// Every setting, in the layout of the file.
    settings: Table,
    given: Table,
    pub(crate) on_error: OnError,
    pub(crate) transforms: Vec<Step>,
}

/// An enabled transform.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    name: String,
    timeout: Duration,
    pub(crate) options: Value,
}

impl Default for Config {
    fn default() -> Self {
        Self::build(Table::new(), SettingsFormat::default(), Trust::BuiltIn)
            .expect("the defaults are valid")
    }
}

impl Config {
    /// Reads the text of a config file.
    ///
    /// # Errors
    /// If it is not in `format`, has a mistake, or does what `trust` does not allow.
    pub fn parse(text: &str, format: SettingsFormat, trust: Trust) -> Result<Self, Error> {
        let given = format.read(text)?;
        // First, as nothing else can be judged without it.
        match given.get("version") {
            Some(version) if version.as_i64() == Some(VERSION) => {
                check_filled(&given, "")?;
                Self::build(given, format, trust)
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

    fn build(given: Table, format: SettingsFormat, trust: Trust) -> Result<Self, Error> {
        let manifests = BUILT_IN.map(|plugin| {
            let manifest = SettingsFormat::Yaml.read(plugin.manifest);
            let manifest = manifest.map(|manifest| serde_json::from_value(manifest.into()));
            let manifest: Manifest = manifest.expect("valid YAML").expect("a valid manifest");
            (manifest, plugin.transform.is_some())
        });
        check_plugins(&given, &manifests.each_ref().map(|(m, _)| &*m.name), trust)?;
        let mut settings = merge(&defaults(manifests), given.clone(), "")?;

        let on_error = match settings["on_error"].as_str() {
            Some("fail") => OnError::Fail,
            Some("warn") => OnError::Warn,
            _ => return Err(wrong("on_error", "must be \"fail\" or \"warn\"")),
        };
        let mut steps = vec![];
        for (name, plugin) in settings["plugins"].as_object().into_iter().flatten() {
            let key = format!("plugins.{name}");
            let Some(timeout) = plugin.get("timeout") else {
                continue;
            };
            let timeout = read_timeout(timeout, &format!("{key}.timeout"), trust)?;
            if plugin["enabled"].as_bool() == Some(true) {
                steps.push(Step {
                    name: name.clone(),
                    timeout,
                    options: plugin["options"].clone(),
                });
            }
        }
        if let Some(order) = given.get("transforms") {
            steps = put_in_order(&steps, order)?;
        }
        let order = steps.iter().map(|step| step.name.clone().into()).collect();
        settings.insert("transforms".into(), Value::Array(order));
        Ok(Self {
            format,
            settings,
            given,
            on_error,
            transforms: steps,
        })
    }

    /// Every value in the format of the file, with whether it is from there or a default.
    #[must_use]
    pub fn describe(&self, file: &str) -> String {
        let mut found = vec![];
        flatten(&self.settings, Some(&self.given), file, &[], &mut found);
        self.format.write(&found)
    }

    /// The options of a renderer.
    pub(crate) fn renderer(&self, name: &str) -> Result<Value, Error> {
        let plugin = &self.settings["plugins"][name];
        if plugin["enabled"].as_bool() == Some(true) {
            return Ok(plugin["options"].clone());
        }
        let key = format!("plugins.{name}.enabled");
        Err(wrong(&key, "no other plugin can write this format"))
    }
}

impl Step {
    pub(crate) fn start(&self) -> Box<dyn Transform> {
        let started = BUILT_IN.iter().find_map(|plugin| {
            let transform = plugin.transform?(self.timeout);
            (transform.name() == self.name).then_some(transform)
        });
        started.expect("only built-in transforms are accepted")
    }
}

pub(crate) fn wrong(key: &str, message: impl Into<String>) -> Error {
    Error::Config {
        key: key.into(),
        message: message.into(),
    }
}

/// Everything a config may hold, except external plugins.
fn defaults(manifests: impl IntoIterator<Item = (Manifest, bool)>) -> Table {
    let mut plugins = Table::new();
    for (manifest, is_transform) in manifests {
        let mut plugin = Table::from_iter([
            ("enabled".into(), true.into()),
            ("options".into(), manifest.defaults.into()),
        ]);
        if is_transform {
            let timeout = format!("{}s", TIMEOUT.as_secs());
            plugin.insert("timeout".into(), timeout.into());
        }
        plugins.insert(manifest.name, plugin.into());
    }
    Table::from_iter([
        ("version".into(), VERSION.into()),
        ("on_error".into(), "fail".into()),
        ("transforms".into(), Value::Array(vec![])),
        ("plugins".into(), plugins.into()),
    ])
}

fn check_plugins(given: &Table, built_in: &[&str], trust: Trust) -> Result<(), Error> {
    let plugins = given.get("plugins").and_then(Value::as_object);
    for (name, plugin) in plugins.into_iter().flatten() {
        let key = join("plugins", name);
        let has_path = plugin.get("path").is_some();
        let path = format!("{key}.path");
        if built_in.contains(&name.as_str()) {
            if has_path {
                return Err(wrong(&path, "this name is reserved for a built-in plugin"));
            }
        } else if !has_path {
            let names = built_in.join(" and ");
            let message = format!("needs a `path`, as the only built-in plugins are {names}");
            return Err(wrong(&key, message));
        } else if trust == Trust::BuiltIn {
            return Err(Error::Untrusted {
                key: path,
                message: "external plugins run programs".into(),
            });
        } else {
            return Err(wrong(&path, "external plugins are not supported yet"));
        }
    }
    Ok(())
}

/// Puts what was given over the defaults, which say what there is and of what type.
fn merge(defaults: &Table, given: Table, at: &str) -> Result<Table, Error> {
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
            (default, value) if kind(default) == kind(&value) => value,
            (default, value) => {
                let message = format!("expected {}, not {}", kind(default), kind(&value));
                return Err(wrong(&key, message));
            }
        };
    }
    Ok(merged)
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Bool(_) => "true or false",
        Value::Array(_) => "an array",
        Value::Object(_) => "a table",
        Value::Null => "nothing",
    }
}

fn read_timeout(value: &Value, key: &str, trust: Trust) -> Result<Duration, Error> {
    let timeout = value.as_str().and_then(|text| {
        let timeout: SignedDuration = text.parse().ok()?;
        Duration::try_from(timeout).ok()
    });
    let timeout = timeout.filter(|timeout| !timeout.is_zero() && *timeout <= LONGEST_TIMEOUT);
    let Some(timeout) = timeout else {
        let message = format!("{value} is not a time such as \"90s\" or \"5m\", up to 24 hours");
        return Err(wrong(key, message));
    };
    if trust == Trust::BuiltIn && timeout > TIMEOUT {
        return Err(Error::Untrusted {
            key: key.into(),
            message: format!("more than the default of {}s", TIMEOUT.as_secs()),
        });
    }
    Ok(timeout)
}

/// Follows the config's `transforms`, which must name each enabled one once.
fn put_in_order(steps: &[Step], order: &Value) -> Result<Vec<Step>, Error> {
    let names = order.as_array().into_iter().flatten();
    let names = names.map(|name| name.as_str().ok_or_else(|| format!("{name} is not a name")));
    let names: Vec<_> = names
        .collect::<Result<_, _>>()
        .map_err(|message| wrong("transforms", message))?;
    let mut seen = BTreeSet::new();
    let mut ordered = vec![];
    for name in names {
        let Some(step) = steps.iter().find(|step| step.name == name) else {
            let message = format!("{name:?} is not an enabled transform");
            return Err(wrong("transforms", message));
        };
        if !seen.insert(name) {
            return Err(wrong("transforms", format!("{name:?} is there twice")));
        }
        ordered.push(step.clone());
    }
    match steps.iter().find(|step| !seen.contains(&*step.name)) {
        Some(step) => {
            let message = format!("lacks {:?}, which is enabled", step.name);
            Err(wrong("transforms", message))
        }
        None => Ok(ordered),
    }
}

fn flatten<'a>(
    table: &'a Table,
    given: Option<&Table>,
    file: &'a str,
    at: &[&'a str],
    found: &mut Vec<(Vec<&'a str>, &'a Value, &'a str)>,
) {
    for (name, value) in table {
        let path = [at, &[name]].concat();
        let given = given.and_then(|given| given.get(name));
        match value.as_object().filter(|inside| !inside.is_empty()) {
            Some(inside) => {
                let given = given.and_then(Value::as_object);
                flatten(inside, given, file, &path, found);
            }
            None => found.push((path, value, given.map_or("default", |_| file))),
        }
    }
}

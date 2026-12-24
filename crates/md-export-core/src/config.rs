//! Reads the config file. Knows no plugin, nor what any of their options mean.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};

use jiff::SignedDuration;
use serde_json::{Map, Value};

use crate::{
    Error, OnError, SettingsFormat,
    format::{check_filled, join},
    program::{Kind, Program},
};

type Table = Map<String, Value>;

const VERSION: i64 = 1;
const TIMEOUT: Duration = Duration::from_mins(1);
const LONGEST_TIMEOUT: Duration = Duration::from_hours(24);

/// What came with md-export: a config that lists its plugins, and the runtimes some need.
#[derive(Clone, Debug)]
pub struct Installed {
    folder: PathBuf,
    /// The path of each plugin.
    plugins: BTreeMap<String, PathBuf>,
}

impl Installed {
    /// Reads `folder/plugins/defaults.yaml`.
    ///
    /// # Errors
    /// If it is missing or wrong, as the installation is then broken.
    pub fn read(folder: &Path) -> Result<Self, Error> {
        let path = folder.join("plugins/defaults.yaml");
        let text = std::fs::read_to_string(&path)
            .map_err(|error| wrong("installation", format!("{}: {error}", path.display())))?;
        let given = SettingsFormat::Yaml.read(&text)?;
        let plugins = given.get("plugins").and_then(Value::as_object);
        let plugins = plugins.into_iter().flatten().filter_map(|(name, plugin)| {
            Some((name.clone(), folder.join(plugin.get("path")?.as_str()?)))
        });
        Ok(Self {
            folder: folder.into(),
            plugins: plugins.collect(),
        })
    }
}

/// What a config may do, depending on who chose it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Only change how the plugins that came with md-export behave, as for a config that was merely found.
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
    pub(crate) renderers: Vec<Step>,
}

/// An enabled plugin.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub(crate) program: Program,
    pub(crate) options: Value,
}

impl Step {
    fn name(&self) -> &str {
        &self.program.manifest.name
    }
}

impl Config {
    /// Reads the text of a config file.
    ///
    /// # Errors
    /// If it is not in `format`, has a mistake, or does what `trust` does not allow.
    pub fn parse(
        text: &str,
        format: SettingsFormat,
        trust: Trust,
        folder: &Path,
        installed: &Installed,
    ) -> Result<Self, Error> {
        let given = format.read(text)?;
        // First, as nothing else can be judged without it.
        match given.get("version") {
            Some(version) if version.as_i64() == Some(VERSION) => {
                check_filled(&given, "")?;
                Self::build(given, format, trust, folder, installed)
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

    /// What applies without a config file.
    ///
    /// # Errors
    /// If a plugin that came with md-export is broken.
    pub fn without_file(installed: &Installed) -> Result<Self, Error> {
        let format = SettingsFormat::default();
        Self::build(
            Table::new(),
            format,
            Trust::BuiltIn,
            Path::new(""),
            installed,
        )
    }

    fn build(
        given: Table,
        format: SettingsFormat,
        trust: Trust,
        folder: &Path,
        installed: &Installed,
    ) -> Result<Self, Error> {
        let mut programs = find_plugins(&given, trust, folder, installed)?;
        let mut settings = merge(&defaults(&programs), given.clone(), "")?;

        let on_error = match settings["on_error"].as_str() {
            Some("fail") => OnError::Fail,
            Some("warn") => OnError::Warn,
            _ => return Err(wrong("on_error", "must be \"fail\" or \"warn\"")),
        };
        let mut steps = vec![];
        let mut renderers: Vec<Step> = vec![];
        for (name, mut program) in std::mem::take(&mut programs) {
            let plugin = &settings["plugins"][&name];
            program.timeout = read_timeout(
                &plugin["timeout"],
                &format!("plugins.{name}.timeout"),
                trust,
            )?;
            if plugin["enabled"].as_bool() != Some(true) {
                continue;
            }
            let options = plugin["options"].clone();
            let is_transform = program.manifest.kind == Kind::Transform;
            let step = Step { program, options };
            if is_transform {
                steps.push(step);
                continue;
            }
            let format = &step.program.manifest.format;
            if let Some(other) = renderers
                .iter()
                .find(|r| r.program.manifest.format == *format)
            {
                let message = format!("writes the same format as {:?}; disable one", other.name());
                return Err(wrong(&format!("plugins.{name}"), message));
            }
            renderers.push(step);
        }
        if let Some(order) = given.get("transforms") {
            steps = put_in_order(&steps, order)?;
        }
        let order = steps.iter().map(|step| step.name().into()).collect();
        settings.insert("transforms".into(), Value::Array(order));
        Ok(Self {
            format,
            settings,
            given,
            on_error,
            transforms: steps,
            renderers,
        })
    }

    /// Every value in the format of the file, with whether it is from there or a default.
    #[must_use]
    pub fn describe(&self, file: &str) -> String {
        let mut found = vec![];
        flatten(&self.settings, Some(&self.given), file, &[], &mut found);
        self.format.write(&found)
    }

    /// The formats that the enabled plugins write, which are also their extensions.
    #[must_use]
    pub fn formats(&self) -> Vec<&str> {
        let formats = self.renderers.iter();
        formats
            .filter_map(|step| step.program.manifest.format.as_deref())
            .collect()
    }

    pub(crate) fn renderer(&self, format: &str) -> Option<&Step> {
        let mut renderers = self.renderers.iter();
        renderers.find(|step| step.program.manifest.format.as_deref() == Some(format))
    }
}

pub(crate) fn wrong(key: &str, message: impl Into<String>) -> Error {
    Error::Config {
        key: key.into(),
        message: message.into(),
    }
}

/// Everything a config may hold.
fn defaults(programs: &[(String, Program)]) -> Table {
    let plugins: Table = programs
        .iter()
        .map(|(name, Program { manifest, .. })| {
            let plugin = Table::from_iter([
                ("path".into(), "".into()),
                ("enabled".into(), manifest.enabled.into()),
                ("options".into(), manifest.defaults.clone().into()),
                ("timeout".into(), format!("{}s", TIMEOUT.as_secs()).into()),
            ]);
            (name.clone(), plugin.into())
        })
        .collect();
    Table::from_iter([
        ("version".into(), VERSION.into()),
        ("on_error".into(), "fail".into()),
        ("transforms".into(), Value::Array(vec![])),
        ("plugins".into(), plugins.into()),
    ])
}

fn find_plugins(
    given: &Table,
    trust: Trust,
    folder: &Path,
    installed: &Installed,
) -> Result<Vec<(String, Program)>, Error> {
    let mut paths = installed.plugins.clone();
    let plugins = given.get("plugins").and_then(Value::as_object);
    for (name, plugin) in plugins.into_iter().flatten() {
        let key = join("plugins", name);
        let Some(path) = plugin.get("path") else {
            if paths.contains_key(name) {
                continue;
            }
            let names: Vec<_> = installed.plugins.keys().map(String::as_str).collect();
            let names = names.join(" and ");
            let message = format!("needs a `path`, as the only installed plugins are {names}");
            return Err(wrong(&key, message));
        };
        let key = format!("{key}.path");
        if trust == Trust::BuiltIn {
            return Err(Error::Untrusted {
                key,
                message: "external plugins run programs".into(),
            });
        }
        let path = path
            .as_str()
            .ok_or_else(|| wrong(&key, "expected a string"))?;
        paths.insert(name.clone(), folder.join(path));
    }
    let runtimes = installed.folder.join("runtimes");
    let find = |(name, path): (String, PathBuf)| {
        let program = Program::find(&name, &path, &runtimes)?;
        Ok((name, program))
    };
    paths.into_iter().map(find).collect()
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
        let Some(step) = steps.iter().find(|step| step.name() == name) else {
            let message = format!("{name:?} is not an enabled transform");
            return Err(wrong("transforms", message));
        };
        if !seen.insert(name) {
            return Err(wrong("transforms", format!("{name:?} is there twice")));
        }
        ordered.push(step.clone());
    }
    match steps.iter().find(|step| !seen.contains(step.name())) {
        Some(step) => {
            let message = format!("lacks {:?}, which is enabled", step.name());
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

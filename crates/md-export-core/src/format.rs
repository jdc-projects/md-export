//! The formats of the config file and plugin manifests, which read into the same values.

use std::{
    fmt::{self, Write},
    path::Path,
};

use serde::{
    Deserialize, Deserializer,
    de::{DeserializeOwned, Error as _, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Value};
use serde_saphyr::Location;

use crate::{Error, config::wrong};

/// How a file of settings is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsFormat {
    #[default]
    Yaml,
    Toml,
}

impl SettingsFormat {
    /// Goes by the extension: `.yaml`, `.yml` or `.toml`.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "yaml" | "yml" => Some(Self::Yaml),
            "toml" => Some(Self::Toml),
            _ => None,
        }
    }

    /// Reads the settings, of which there are none if the file holds something else.
    /// The settings that `text` has.
    ///
    /// # Errors
    /// If it is not in this format, or not a table.
    pub fn read(self, text: &str) -> Result<Map<String, Value>, Error> {
        match self {
            Self::Yaml => match read_yaml(text)? {
                Value::Object(table) => Ok(table),
                _ => Ok(Map::new()),
            },
            Self::Toml => {
                let table: toml::Table = toml::from_str(text).map_err(|error| {
                    let before = error.span().and_then(|span| text.get(..span.start));
                    Error::Syntax {
                        line: before.map_or(1, |before| before.matches('\n').count() + 1),
                        message: error.message().into(),
                    }
                })?;
                table_from_toml(table, "")
            }
        }
    }

    /// A key at the top with its value, as it would be written.
    pub(crate) fn line(self, name: &str, value: &Value) -> String {
        match self {
            Self::Yaml => format!("{}: {}", yaml_key(name), quote(value)),
            Self::Toml => format!("{} = {}", join("", name), toml_value(value)),
        }
    }

    /// Writes the values, each followed by a comment saying where it came from.
    pub(crate) fn write(self, values: &[Shown]) -> String {
        let mut text = String::new();
        let mut above: &[&str] = &[];
        // Those that comments opened since the last value.
        let mut noted: Option<&[&str]> = None;
        for shown in values {
            let (name, tables) = shown.path.split_last().expect("a value has a name");
            let open = noted.filter(|_| shown.is_comment).unwrap_or(above);
            let start = match self {
                Self::Yaml => yaml_tables(open, tables),
                Self::Toml => tables.iter().map(|table| join("", table) + ".").collect(),
            };
            let line = format!(
                "{start}{}  # {}",
                self.line(name, shown.value),
                shown.origin
            );
            if shown.is_comment {
                noted = Some(tables);
                let _ = writeln!(text, "# {}", line.replace('\n', "\n# "));
            } else {
                (above, noted) = (tables, None);
                text += &line;
                text.push('\n');
            }
        }
        text
    }
}

/// A value of a config, to show where it is from.
pub(crate) struct Shown<'a> {
    pub(crate) path: Vec<&'a str>,
    pub(crate) value: &'a Value,
    pub(crate) origin: &'a str,
    /// Whether it is only there to be seen.
    pub(crate) is_comment: bool,
}

/// The lines that open the tables not open already, and the indent of what goes in them.
fn yaml_tables(open: &[&str], tables: &[&str]) -> String {
    let same = open.iter().zip(tables).take_while(|(a, b)| a == b);
    let mut text = String::new();
    for (depth, table) in tables.iter().enumerate().skip(same.count()) {
        let _ = writeln!(text, "{}{}:", "  ".repeat(depth), yaml_key(table));
    }
    text + &"  ".repeat(tables.len())
}

/// Reads the parts of YAML that `T` has, with each scalar as it is written if `T` takes text.
pub(crate) fn read_as_text<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_saphyr::from_str_with_options(text, yaml_options()).ok()
}

fn yaml_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        budget: serde_saphyr::budget! { max_aliases: 0, max_anchors: 0 },
        merge_keys: serde_saphyr::options::MergeKeyPolicy::Error,
        reject_unsupported_tags: true,
        // What only some YAML readers take for a boolean or number is text, such as `no` and `0755`.
        strict_booleans: true,
        leading_zero_numbers_as_strings: true,
        allow_numeric_underscores: false,
        with_snippet: false,
    }
}

fn read_yaml(text: &str) -> Result<Value, Error> {
    let read = serde_saphyr::from_str_with_options::<Yaml>(text, yaml_options());
    read.map(|Yaml(value)| value).map_err(|error| {
        let location = error.location().unwrap_or(Location::UNKNOWN);
        Error::Syntax {
            line: usize::try_from(location.line()).unwrap_or(1).max(1),
            message: yaml_message(error.without_snippet(), location)
                + braces_hint(text, location.line()),
        }
    })
}

/// As `Value`, but refuses keys that differ only in type, such as `1` and `"1"`.
struct Yaml(Value);

impl<'de> Deserialize<'de> for Yaml {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(YamlVisitor).map(Self)
    }
}

struct YamlVisitor;

impl<'de> Visitor<'de> for YamlVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a setting")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut array = vec![];
        while let Some(Yaml(item)) = items.next_element()? {
            array.push(item);
        }
        Ok(array.into())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        let mut table = Map::new();
        while let Some((name, Yaml(value))) = entries.next_entry::<String, _>()? {
            if table.contains_key(&name) {
                return Err(A::Error::custom(format!("{name:?} is there twice")));
            }
            table.insert(name, value);
        }
        Ok(table.into())
    }
}

/// The library's own messages for these suggest changing its options.
/// YAML takes a value that starts with a variable for something else.
pub(crate) fn braces_hint(text: &str, line: u64) -> &'static str {
    let line = usize::try_from(line).unwrap_or_default();
    let line = text.lines().nth(line.saturating_sub(1)).unwrap_or_default();
    let starts = |start: &str| line.contains(&format!("{start}{{{{"));
    if [": ", "- ", "[", ", "].into_iter().any(starts) {
        "; put text that starts with `{{` in quotes"
    } else {
        ""
    }
}

fn yaml_message(error: &serde_saphyr::Error, location: Location) -> String {
    use serde_saphyr::{Error, budget::BudgetBreach};
    match error {
        Error::Budget {
            breach: BudgetBreach::Anchors { .. } | BudgetBreach::Aliases { .. },
            ..
        }
        | Error::UnknownAnchor { .. } => "anchors and aliases (`&` and `*`) are not allowed".into(),
        Error::Budget {
            breach: BudgetBreach::Depth { .. },
            ..
        } => "nested too deeply".into(),
        Error::Budget { .. } => "too much for a config".into(),
        Error::MergeKeyNotAllowed { .. } => "`<<` is not allowed".into(),
        Error::NullIntoString { .. } => "a key is empty; quote it if it is text".into(),
        Error::NonFiniteFloat { value, .. } => format!("{value} is not a number to use here"),
        Error::MultipleDocuments { .. } => "only one document is allowed".into(),
        Error::DuplicateMappingKey { key, .. } => {
            format!("{:?} is there twice", key.as_deref().unwrap_or_default())
        }
        _ => {
            let (line, column) = (location.line(), location.column());
            let message = error.to_string();
            let place = format!(" at line {line}, column {column}");
            message.strip_suffix(&place).unwrap_or(&message).into()
        }
    }
}

/// An empty value is more often a mistake, such as a colour without quotes, than meant.
pub(crate) fn check_filled(table: &Map<String, Value>, at: &str) -> Result<(), Error> {
    table
        .iter()
        .try_for_each(|(name, value)| check_value(value, &join(at, name)))
}

fn check_value(value: &Value, key: &str) -> Result<(), Error> {
    match value {
        Value::Null => Err(wrong(
            key,
            "empty; a value that starts with `#` needs quotes",
        )),
        Value::Array(items) => items.iter().try_for_each(|item| check_value(item, key)),
        Value::Object(table) => check_filled(table, key),
        _ => Ok(()),
    }
}

fn table_from_toml(table: toml::Table, at: &str) -> Result<Map<String, Value>, Error> {
    let entries = table.into_iter().map(|(name, value)| {
        let value = from_toml(value, &join(at, &name))?;
        Ok((name, value))
    });
    entries.collect()
}

fn from_toml(value: toml::Value, key: &str) -> Result<Value, Error> {
    Ok(match value {
        toml::Value::String(text) => text.into(),
        toml::Value::Integer(number) => number.into(),
        toml::Value::Float(number) if !number.is_finite() => {
            return Err(wrong(key, format!("{number} is not a number to use here")));
        }
        toml::Value::Float(number) => number.into(),
        toml::Value::Boolean(value) => value.into(),
        toml::Value::Datetime(_) => return Err(wrong(key, "a date or time needs quotes")),
        toml::Value::Array(items) => {
            let items = items.into_iter().map(|item| from_toml(item, key));
            items.collect::<Result<_, _>>()?
        }
        toml::Value::Table(table) => table_from_toml(table, key)?.into(),
    })
}

fn toml_value(value: &Value) -> String {
    toml::Value::try_from(value).map_or_else(|_| value.to_string(), |value| value.to_string())
}

/// Quoted only where YAML would otherwise read something else.
fn yaml_key(name: &str) -> String {
    let is_read_back = |read: Value| read.as_object().is_some_and(|read| read.contains_key(name));
    if read_yaml(&format!("{name}: 1")).is_ok_and(is_read_back) {
        name.into()
    } else {
        quote(&name.into())
    }
}

/// Adds to a dotted key, as TOML writes them and messages show them.
pub(crate) fn join(at: &str, name: &str) -> String {
    let is_bare = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let name = if !name.is_empty() && name.chars().all(is_bare) {
        name.into()
    } else {
        quote(&name.into())
    };
    if at.is_empty() {
        name
    } else {
        format!("{at}.{name}")
    }
}

/// As JSON, which YAML reads, as TOML does its strings, but for some characters.
fn quote(value: &Value) -> String {
    let mut text = String::new();
    for c in value.to_string().chars() {
        if c.is_control() || matches!(c, '\u{feff}' | '\u{fffe}' | '\u{ffff}') {
            let _ = write!(text, "\\u{:04x}", u32::from(c));
        } else {
            text.push(c);
        }
    }
    text
}

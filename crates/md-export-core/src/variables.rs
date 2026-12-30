//! Puts the values of variables where a document or a config has `{{name}}`. A value is only ever text: it is put in after
//! Markdown and HTML are read.

use std::collections::BTreeMap;

use md_export_contract::{Kind, Node};
use percent_encoding::{AsciiSet, CONTROLS, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    At, Error, OnError, Warning,
    config::{Table, kind, wrong},
    format::{join, read_as_text},
};

pub(crate) type Values = BTreeMap<String, String>;

/// The word after the language of a block of code that has variables.
const IN_CODE: &str = "variables";

/// What no address has as it is.
const NOT_IN_URL: &AsciiSet = &CONTROLS.add(b' ').add(b'"').add(b'<').add(b'>');
/// What would end a path, or mean something else in it.
const NOT_IN_PATH: &AsciiSet = &NOT_IN_URL
    .add(b'#')
    .add(b'%')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');
const NOT_IN_QUERY: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The values that a config and a job have. Those of a document come between them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Given {
    pub(crate) config: Values,
    pub(crate) job: Values,
    /// Those that win over all others.
    pub(crate) set: Values,
}

impl Given {
    /// Without those of any document.
    pub(crate) fn alone(&self) -> Values {
        self.with(Values::new())
    }

    pub(crate) fn with(&self, document: Values) -> Values {
        let mut all = self.config.clone();
        all.extend(document);
        all.extend(self.job.clone());
        all.extend(self.set.clone());
        all
    }
}

pub(crate) fn read(given: &Value, at: &str) -> Result<Values, Error> {
    let given = given.as_object().into_iter().flatten();
    let read = given.map(|(name, value)| {
        let wrong = |message: String| wrong(&join(at, name), message);
        check_name(name).map_err(wrong)?;
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Bool(_) => value.to_string(),
            Value::Number(number) if !number.is_f64() => value.to_string(),
            // 2.60 is 2.6 by now.
            Value::Number(_) => return Err(wrong(format!("must be in quotes, as in \"{value}\""))),
            _ => return Err(wrong(format!("expected text, not {}", kind(value)))),
        };
        Ok((name.clone(), text))
    });
    read.collect()
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Written {
    variables: BTreeMap<String, String>,
    jobs: BTreeMap<String, WrittenJob>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct WrittenJob {
    variables: BTreeMap<String, String>,
}

/// Has 2.60 stay so in a config in YAML, which would be the number 2.6.
pub(crate) fn keep_numbers(settings: &mut Table, yaml: &str) {
    let Some(written) = read_as_text::<Written>(yaml) else {
        return; // It has another mistake, which is found later.
    };
    keep(settings, &written.variables);
    let mut jobs = settings.get_mut("jobs").and_then(Value::as_object_mut);
    for (name, WrittenJob { variables }) in written.jobs {
        let job = jobs.as_mut().and_then(|jobs| jobs.get_mut(&name));
        if let Some(job) = job.and_then(Value::as_object_mut) {
            keep(job, &variables);
        }
    }
}

fn keep(settings: &mut Table, written: &Values) {
    let given = settings.get_mut("variables").and_then(Value::as_object_mut);
    let given = given.into_iter().flatten();
    for (name, value) in given.filter(|(_, value)| value.is_number()) {
        if let Some(text) = written.get(name) {
            *value = text.clone().into();
        }
    }
}

pub(crate) fn check_name(name: &str) -> Result<(), String> {
    if is_name(name) {
        return Ok(());
    }
    Err(format!(
        "{name:?} is not a name: it must begin with a letter, and have only letters, digits, `_` and `-`"
    ))
}

fn is_name(name: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    name.starts_with(char::is_alphabetic) && name.chars().all(is_part)
}

/// The first `{{name}}` in `text`, as what is before it, the name and what is after it.
fn split(text: &str) -> Option<(&str, &str, &str)> {
    let mut from = 0;
    while let Some(found) = text[from..].find("{{") {
        let start = from + found;
        let (before, after) = (&text[..start], &text[start + 2..]);
        if !before.ends_with('$')
            && let Some((name, after)) = after.split_once("}}")
            && is_name(name.trim())
        {
            return Some((before, name.trim(), after));
        }
        from = start + 1;
    }
    None
}

/// The name in a `{{name}}` that `text` starts with, and what is after it.
pub(crate) fn at_start(text: &str) -> Option<(&str, &str)> {
    let (before, name, after) = split(text)?;
    before.is_empty().then_some((name, after))
}

/// Puts in the values. After `escape`, it leaves out that and keeps what follows. `put` makes a value fit after what is
/// before it, and `lacks` hears of a name without one, and what is before that.
fn replace(
    text: &str,
    values: &Values,
    escape: char,
    put: impl Fn(&str, &str) -> String,
    mut lacks: impl FnMut(&str, &str),
) -> String {
    let mut done = String::new();
    let mut rest = text;
    while let Some((before, name, after)) = split(rest) {
        let whole = &rest[before.len()..rest.len() - after.len()];
        let start = text.len() - rest.len() + before.len();
        if let Some(before) = before.strip_suffix(escape) {
            done.push_str(before);
            done.push_str(whole);
        } else if let Some(value) = values.get(name) {
            done.push_str(before);
            done.push_str(&put(value, &done));
        } else {
            done.push_str(before);
            done.push_str(whole);
            lacks(name, &text[..start]);
        }
        rest = after;
    }
    done + rest
}

fn as_is(value: &str, _: &str) -> String {
    value.into()
}

/// Encoded as its place in an address needs. One at the start may be an address itself.
fn in_url(value: &str, before: &str) -> String {
    let not_there = if before.is_empty() {
        NOT_IN_URL
    } else if before.contains(['?', '#']) {
        NOT_IN_QUERY
    } else {
        NOT_IN_PATH
    };
    utf8_percent_encode(value, not_there).to_string()
}

pub(crate) fn no_value(name: &str, values: &Values) -> String {
    let known: Vec<_> = values.keys().map(String::as_str).collect();
    let known = if known.is_empty() {
        String::new()
    } else {
        format!(", only for: {}", known.join(", "))
    };
    format!("no value for {{{{{name}}}}}{known}")
}

/// Text that is not in a document, such as a title in a config, in which every name must have a value.
pub(crate) fn fill_text(text: &str, values: &Values) -> Result<String, String> {
    let mut missing = None;
    let filled = replace(text, values, '\\', as_is, |name, _| {
        missing.get_or_insert_with(|| no_value(name, values));
    });
    missing.map_or(Ok(filled), Err)
}

/// The same for a place to write to, which no value may move to another folder.
pub(crate) fn fill_path(text: &str, values: &Values) -> Result<String, String> {
    let mut rest = text;
    while let Some((_, name, after)) = split(rest) {
        let is_wrong = |value: &String| {
            value.is_empty()
                || value.contains(['/', '\\'])
                || value.contains(char::is_control)
                || value.contains("..")
        };
        if let Some(value) = values.get(name).filter(|value| is_wrong(value)) {
            return Err(format!(
                "{{{{{name}}}}} is {value:?}, which cannot be part of the name of a file"
            ));
        }
        rest = after;
    }
    fill_text(text, values)
}

/// What stands for the `\` before a `{` that has one, as nothing in `markdown` is the same.
pub(crate) fn escape_for(markdown: &str) -> char {
    let mut unused = '\u{fdd0}'..='\u{fdef}'; // which no text may have
    unused
        .find(|c| !markdown.contains(*c))
        .unwrap_or('\u{fdd0}')
}

/// Puts the values in a document.
pub(crate) struct Filler<'a> {
    pub(crate) values: &'a Values,
    pub(crate) on_error: OnError,
    pub(crate) escape: char,
    pub(crate) warnings: &'a mut Vec<Warning>,
}

impl Filler<'_> {
    pub(crate) fn fill(&mut self, node: &mut Node) -> Result<(), Error> {
        let at = At::node(node);
        let escape = self.escape;
        match &mut node.kind {
            Kind::Text { value } => self.text(value, escape, as_is, &at)?,
            Kind::Code { meta, value, .. } if has_word(meta.as_deref()) => {
                *meta = without_word(meta.as_deref());
                let first = At {
                    line: at.line.map(|line| line + 1),
                    file: at.file.clone(),
                };
                self.text(value, '\\', as_is, &first)?;
            }
            Kind::Link { url, title, .. } => {
                self.text(url, escape, in_url, &at)?;
                self.optional(title, &at)?;
            }
            Kind::Image { url, title, alt } => {
                self.text(url, escape, in_url, &at)?;
                self.optional(title, &at)?;
                self.optional(alt, &at)?;
            }
            _ => {}
        }
        if let Some(data) = &mut node.data {
            for name in data.names.iter_mut().chain(&mut data.end_names) {
                self.text(name, escape, as_is, &at)?;
            }
        }
        for child in node.children_mut().into_iter().flatten() {
            self.fill(child)?;
        }
        Ok(())
    }

    /// That of a title or author.
    pub(crate) fn metadata(&mut self, text: &mut String) -> Result<(), Error> {
        self.text(text, '\\', as_is, &At::line(1))
    }

    fn optional(&mut self, text: &mut Option<String>, at: &At) -> Result<(), Error> {
        let escape = self.escape;
        text.as_mut()
            .map_or(Ok(()), |text| self.text(text, escape, as_is, at))
    }

    fn text(
        &mut self,
        text: &mut String,
        escape: char,
        put: impl Fn(&str, &str) -> String,
        at: &At,
    ) -> Result<(), Error> {
        let mut missing = vec![];
        let filled = replace(text, self.values, escape, put, |name, before| {
            missing.push(Warning {
                at: At {
                    file: at.file.clone(),
                    line: at.line.map(|line| line + before.matches('\n').count()),
                },
                message: no_value(name, self.values),
            });
        });
        *text = if escape == self.escape {
            filled.replace(escape, "")
        } else {
            filled
        };
        if self.on_error == OnError::Warn {
            self.warnings.append(&mut missing);
        }
        let first = missing.into_iter().next();
        first.map_or(Ok(()), |Warning { at, message }| {
            Err(Error::Document { at, message })
        })
    }
}

fn has_word(meta: Option<&str>) -> bool {
    meta.is_some_and(|meta| meta.split_whitespace().any(|word| word == IN_CODE))
}

/// The rest is for whoever else reads it.
fn without_word(meta: Option<&str>) -> Option<String> {
    let words = meta?.split_whitespace().filter(|word| *word != IN_CODE);
    let rest: Vec<_> = words.collect();
    (!rest.is_empty()).then(|| rest.join(" "))
}

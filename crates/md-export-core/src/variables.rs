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
    // Another mistake is why a number was not kept as it is written.
    let mut given: Vec<_> = given.collect();
    given.sort_by_key(|(_, value)| value.is_f64());
    let read = given.into_iter().map(|(name, value)| {
        let wrong = |message: String| wrong(&join(at, name), message);
        check_name(name).map_err(wrong)?;
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Bool(_) => value.to_string(),
            Value::Number(number) if !number.is_f64() => value.to_string(),
            // 2.60 is 2.6 by now.
            Value::Number(_) => {
                return Err(wrong("must be in quotes, as 2.60 would become 2.6".into()));
            }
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

fn is_part(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

fn is_name(name: &str) -> bool {
    name.starts_with(char::is_alphabetic) && name.chars().all(is_part)
}

/// The first `{{name}}` in `text` at or after `from`, as what is before it, the name and what is after it.
fn split(text: &str, from: usize) -> Option<(&str, &str, &str)> {
    let mut from = from;
    while let Some(found) = text[from..].find("{{") {
        let start = from + found;
        let (before, after) = (&text[..start], &text[start + 2..]);
        if !before.ends_with('$')
            && let Some((name, after)) = name_until_end(after)
        {
            return Some((before, name, after));
        }
        from = start + 1;
    }
    None
}

/// Looks no further than the first character that is not of a name, as a text may have many `{{`.
fn name_until_end(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let end = text.find(|c: char| !is_part(c))?;
    let (name, rest) = text.split_at(end);
    let after = rest.trim_start().strip_prefix("}}")?;
    is_name(name).then_some((name, after))
}

/// The name in a `{{name}}` that is at `start` in `text`, and what is after it.
pub(crate) fn at(text: &str, start: usize) -> Option<(&str, &str)> {
    let (before, name, after) = split(text, start)?;
    (before.len() == start).then_some((name, after))
}

/// Puts in the values. `put` makes one fit after what is before it, and `lacks` hears of a name without one, and where it is.
/// One right after `escape` stays.
fn replace(
    text: &str,
    values: &Values,
    escape: Option<char>,
    put: impl Fn(&str, &str) -> String,
    mut lacks: impl FnMut(&str, usize),
) -> String {
    let mut done = String::new();
    let mut from = 0;
    while let Some((before, name, after)) = split(text, from) {
        let (start, end) = (before.len(), text.len() - after.len());
        done.push_str(&text[from..start]);
        let is_escaped = escape.is_some_and(|escape| before.ends_with(escape));
        match values.get(name) {
            Some(value) if !is_escaped => done.push_str(&put(value, &done)),
            _ => done.push_str(&text[start..end]),
        }
        if !is_escaped && !values.contains_key(name) {
            lacks(name, start);
        }
        from = end;
    }
    done + &text[from..]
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
    let filled = replace(text, values, None, as_is, |name, _| {
        missing.get_or_insert_with(|| no_value(name, values));
    });
    missing.map_or(Ok(filled), Err)
}

/// The same for a place to write to, which no value may move to another folder.
pub(crate) fn fill_path(text: &str, values: &Values) -> Result<String, String> {
    let mut from = 0;
    while let Some((_, name, after)) = split(text, from) {
        let is_wrong = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
        let is_wrong = |value: &str| value.trim().is_empty() || value.contains(is_wrong);
        if let Some(value) = values.get(name).filter(|value| is_wrong(value)) {
            return Err(format!(
                "{{{{{name}}}}} is {value:?}, which cannot be part of the name of a file"
            ));
        }
        from = text.len() - after.len();
    }
    // Several values, or one beside a point, can make a name such as `..` too.
    for part in text.split(['/', '\\']) {
        let name = fill_text(part, values)?;
        if name != part && name.ends_with(['.', ' ']) {
            return Err(format!("{name:?} cannot be the name of a file"));
        }
    }
    fill_text(text, values)
}

/// Has a character that `markdown` has nowhere in place of each `\` that keeps a `{` from having a meaning, and gives that.
/// Markdown and HTML would forget it.
pub(crate) fn mark_escapes(markdown: &str) -> (String, char) {
    let mut unused = '\u{fdd0}'..='\u{fdef}'; // which no text may have
    let unused = unused.find(|c| !markdown.contains(*c));
    let mark = unused.unwrap_or('\u{fdd0}');
    let mut marked = String::new();
    let mut is_escaped = false;
    let mut characters = markdown.chars().peekable();
    while let Some(c) = characters.next() {
        is_escaped = c == '\\' && !is_escaped;
        let is_mark = is_escaped && characters.peek() == Some(&'{');
        marked.push(if is_mark { mark } else { c });
    }
    (marked, mark)
}

/// Puts the values in a document.
pub(crate) struct Filler<'a> {
    /// `None` if there are no variables, and only the marks are to go.
    pub(crate) values: Option<&'a Values>,
    pub(crate) on_error: OnError,
    /// Of [`mark_escapes`].
    pub(crate) mark: char,
    pub(crate) warnings: &'a mut Vec<Warning>,
}

impl Filler<'_> {
    pub(crate) fn fill(&mut self, node: &mut Node) -> Result<(), Error> {
        let at = At::node(node);
        match &mut node.kind {
            Kind::Text { value } => self.text(value, as_is, &at)?,
            Kind::Code { lang, meta, value } => {
                for text in [&mut *lang, meta]
                    .into_iter()
                    .flatten()
                    .chain([&mut *value])
                {
                    self.unmark(text);
                }
                if self.values.is_some() && take_word(lang, meta) {
                    let first = At {
                        line: at.line.map(|line| line + 1),
                        file: at.file.clone(),
                    };
                    self.text(value, as_is, &first)?;
                }
            }
            Kind::InlineCode { value } | Kind::Math { value } | Kind::InlineMath { value } => {
                self.unmark(value);
            }
            Kind::Link { url, title, .. } => {
                self.text(url, in_url, &at)?;
                self.optional(title, &at)?;
            }
            Kind::Image { url, title, alt } => {
                self.text(url, in_url, &at)?;
                self.optional(title, &at)?;
                self.optional(alt, &at)?;
            }
            _ => {}
        }
        if let Some(data) = &mut node.data {
            for name in data.names.iter_mut().chain(&mut data.end_names) {
                self.text(name, as_is, &at)?;
            }
        }
        self.check_addresses(node)?;
        for child in node.children_mut().into_iter().flatten() {
            self.fill(child)?;
        }
        Ok(())
    }

    /// That of a title or author.
    pub(crate) fn metadata(&mut self, text: &mut String) -> Result<(), Error> {
        self.text(text, as_is, &At::line(1))
    }

    /// An address ends at a space, so one with `{{ name }}` is cut off there.
    fn check_addresses(&mut self, node: &Node) -> Result<(), Error> {
        if self.values.is_none() {
            return Ok(());
        }
        for pair in node.children().windows(2) {
            let (Kind::Link { url, .. }, Kind::Text { value }) = (&pair[0].kind, &pair[1].kind)
            else {
                continue;
            };
            if url.ends_with("{{")
                && let Some((name, _)) = name_until_end(value)
            {
                let message = format!("{{{{{name}}}}} cannot have spaces in an address");
                self.wrong(vec![Warning {
                    at: At::node(&pair[1]),
                    message,
                }])?;
            }
        }
        Ok(())
    }

    /// Gives code back its `\`.
    fn unmark(&self, text: &mut String) {
        if text.contains(self.mark) {
            *text = text.replace(self.mark, "\\");
        }
    }

    fn optional(&mut self, text: &mut Option<String>, at: &At) -> Result<(), Error> {
        text.as_mut()
            .map_or(Ok(()), |text| self.text(text, as_is, at))
    }

    fn text(
        &mut self,
        text: &mut String,
        put: impl Fn(&str, &str) -> String,
        at: &At,
    ) -> Result<(), Error> {
        let mut missing = vec![];
        if let Some(values) = self.values {
            let (mut line, mut counted) = (at.line, 0);
            *text = replace(text, values, Some(self.mark), put, |name, start| {
                let more = text[counted..start].matches('\n').count();
                (line, counted) = (line.map(|line| line + more), start);
                let file = at.file.clone();
                missing.push(Warning {
                    at: At { file, line },
                    message: no_value(name, values),
                });
            });
        }
        if text.contains(self.mark) {
            *text = text.replace(self.mark, "");
        }
        self.wrong(missing)
    }

    fn wrong(&mut self, mut found: Vec<Warning>) -> Result<(), Error> {
        if self.on_error == OnError::Warn {
            self.warnings.append(&mut found);
        }
        let first = found.into_iter().next();
        first.map_or(Ok(()), |Warning { at, message }| {
            Err(Error::Document { at, message })
        })
    }
}

/// Whether a block of code has the word for variables, which only the core needs to see. The rest is for whoever else reads it.
fn take_word(lang: &mut Option<String>, meta: &mut Option<String>) -> bool {
    if lang.as_deref() == Some(IN_CODE) && meta.is_none() {
        *lang = None; // it has no language
        return true;
    }
    let words = meta.as_deref().unwrap_or_default().split_whitespace();
    let rest: Vec<_> = words.clone().filter(|word| *word != IN_CODE).collect();
    if rest.len() == words.count() {
        return false;
    }
    *meta = (!rest.is_empty()).then(|| rest.join(" "));
    true
}

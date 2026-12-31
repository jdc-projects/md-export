use std::collections::{BTreeMap, BTreeSet};

use comrak::{
    Arena, Options,
    nodes::{ListType, Node as Source, NodeValue, TableAlignment},
    parse_document,
};
use jiff::{Timestamp, civil, tz::TimeZone};
use md_export_contract::{Align, Data, Kind, Node, Point, Position, Syntax};
use serde::{
    Deserialize,
    de::{DeserializeOwned, IgnoredAny},
};
use serde_json::Value;
use serde_saphyr::Spanned;

use crate::{
    At, Error, Warning, captions,
    format::braces_hint,
    html, limits, notes, pages,
    variables::{Values, check_name},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub root: Node,
    pub metadata: Metadata,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub authors: Vec<String>,
    pub date: Option<Timestamp>,
    pub lang: Option<String>,
    /// Its own variables.
    pub variables: BTreeMap<String, String>,
}

/// Reads Markdown as GitHub does, with optional front matter and any other `syntax` asked for.
///
/// # Errors
/// If the front matter is not valid, the document is nested too deeply, or a table is too wide.
pub fn parse(
    markdown: &str,
    syntax: &[Syntax],
    warnings: &mut Vec<Warning>,
) -> Result<Document, Error> {
    parse_marked(markdown, syntax, None, warnings)
}

/// As [`parse`], of text that has `mark` for some `\`, which stays where the text of the document has it.
pub(crate) fn parse_marked(
    markdown: &str,
    syntax: &[Syntax],
    mark: Option<char>,
    warnings: &mut Vec<Warning>,
) -> Result<Document, Error> {
    let known = warnings.len();
    let own = Some(Metadata::default());
    let mut document = read(markdown, syntax, own, mark, warnings)?;
    html::settle_all(&mut document.root);
    pages::leave_out_inside(&mut document.root, warnings);
    let metadata = &document.metadata;
    if metadata.title.is_none() && metadata.subtitle.is_none() {
        pages::without_first(&mut document.root);
    }
    warnings[known..].sort_by_key(|warning| warning.at.line);
    Ok(document)
}

/// Reads a file that becomes part of another, and leaves out its front matter.
pub(crate) fn parse_part(
    markdown: &str,
    syntax: &[Syntax],
    mark: Option<char>,
    warnings: &mut Vec<Warning>,
) -> Result<Node, Error> {
    read(markdown, syntax, None, mark, warnings).map(|document| document.root)
}

fn read(
    markdown: &str,
    syntax: &[Syntax],
    metadata: Option<Metadata>,
    mark: Option<char>,
    warnings: &mut Vec<Warning>,
) -> Result<Document, Error> {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options(syntax));
    check_depth(root)?;
    let mut parser = Parser {
        metadata,
        mark,
        warnings,
    };
    let mut root = Node {
        kind: Kind::Root {
            children: parser.children(root)?,
        },
        position: Some(position(root)),
        data: None,
    };
    html::read(&mut root, parser.warnings)?;
    let lines: Vec<_> = markdown.lines().collect();
    captions::find(&mut root, &lines, parser.warnings);
    warn_of_notes(&root, parser.warnings);
    limits::check(&root, limits::DEPTH).map_err(|(at, message)| Error::Document { at, message })?;
    Ok(Document {
        root,
        metadata: parser.metadata.unwrap_or_default(),
    })
}

/// Renderers have a footnote where the text refers to it, so one that the text does not lead to would be lost quietly.
fn warn_of_notes(root: &Node, warnings: &mut Vec<Warning>) {
    let mut all = vec![];
    find_notes(root, &mut all);
    let mut notes = BTreeMap::new();
    for (name, note) in &all {
        notes.entry(*name).or_insert(*note);
    }
    let shown = notes::order(root);
    let shown: BTreeSet<_> = shown.iter().map(String::as_str).collect();
    for (name, note) in all {
        let reason = if !shown.contains(name) {
            "nothing in the text refers to it"
        } else if !std::ptr::eq(notes[name], note) {
            "there is one of the same name before it"
        } else {
            continue;
        };
        warnings.push(Warning {
            at: At::node(note),
            message: format!("footnote is left out, as {reason}"),
        });
    }
}

fn find_notes<'a>(node: &'a Node, found: &mut Vec<(&'a str, &'a Node)>) {
    if let Kind::FootnoteDefinition { identifier, .. } = &node.kind {
        found.push((identifier, node));
    }
    node.children()
        .iter()
        .for_each(|child| find_notes(child, found));
}

/// With a break in a line as a space, which the parser does only where the footnote is not left out.
fn name_of_note(name: &str) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Turns what no renderer knows into code.
pub(crate) fn remove_optional(node: &mut Node) {
    match &mut node.kind {
        Kind::Math { value } => {
            node.kind = Kind::Code {
                lang: None,
                meta: None,
                value: std::mem::take(value),
            }
        }
        Kind::InlineMath { value } => {
            node.kind = Kind::InlineCode {
                value: value.replace('\n', " "),
            }
        }
        _ => {}
    }
    for child in node.children_mut().into_iter().flatten() {
        remove_optional(child);
    }
}

fn options(syntax: &[Syntax]) -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.front_matter_delimiter = Some("---".into());
    let math = syntax.contains(&Syntax::Math);
    options.extension.math_dollars = math;
    options.extension.math_dollars_block = math;
    options.parse.leave_footnote_definitions = true;
    options.parse.sourcepos_chars = true;
    options
}

/// Walks without recursion, as the document may be nested deeply enough to exhaust the stack.
fn check_depth(root: Source<'_>) -> Result<(), Error> {
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > limits::DEPTH {
            return Err(Error::Document {
                at: At::line(position(node).start.line),
                message: limits::too_deep(limits::DEPTH),
            });
        }
        pending.extend(node.children().map(|child| (child, depth + 1)));
    }
    Ok(())
}

fn position(node: Source<'_>) -> Position {
    let range = node.data().sourcepos;
    Position {
        start: Point {
            line: range.start.line,
            column: range.start.column,
        },
        end: Point {
            line: range.end.line,
            column: range.end.column + 1,
        },
    }
}

struct Parser<'w> {
    /// `None` if front matter is to be left out.
    metadata: Option<Metadata>,
    /// Instead of some `\`.
    mark: Option<char>,
    warnings: &'w mut Vec<Warning>,
}

impl Parser<'_> {
    fn children(&mut self, parent: Source<'_>) -> Result<Vec<Node>, Error> {
        let mut nodes: Vec<Node> = vec![];
        for child in parent.children() {
            if let Some(data) = self.page_mark(child) {
                nodes.push(pages::mark(data, position(child)));
                continue;
            }
            let Some(kind) = self.kind(child)? else {
                continue;
            };
            let position = position(child);
            if let Kind::Text { value } = &kind
                && let Some(Node {
                    kind: Kind::Text { value: before },
                    position: Some(range),
                    ..
                }) = nodes.last_mut()
            {
                before.push_str(value);
                range.end = position.end;
                continue;
            }
            nodes.push(Node {
                kind,
                position: Some(position),
                data: None,
            });
        }
        Ok(nodes)
    }

    /// For a comment that says where a page starts. In a line of text none can.
    fn page_mark(&mut self, node: Source<'_>) -> Option<Data> {
        match &node.data().value {
            NodeValue::HtmlBlock(html) => pages::of_comment(&html.literal),
            NodeValue::HtmlInline(html) => {
                let data = pages::of_comment(html)?;
                let at = At::line(position(node).start.line);
                self.warnings.push(pages::misplaced(Some(&data), at));
                None
            }
            _ => None,
        }
    }

    /// `None` for what has no place in the tree.
    fn kind(&mut self, node: Source<'_>) -> Result<Option<Kind>, Error> {
        let line = position(node).start.line;
        match &node.data().value {
            NodeValue::FrontMatter(text) => {
                match &mut self.metadata {
                    Some(metadata) => {
                        *metadata = front_matter(&unmarked(text, self.mark))?;
                        self.warn_of_fields(&unmarked(text, self.mark))?;
                    }
                    // Text between two rules looks the same, and must not disappear.
                    None => _ = read_front_matter::<AnySettings>(text)?,
                }
                return Ok(None);
            }
            NodeValue::HtmlBlock(html) => {
                let kind = html_kind(&unmarked_html(&html.literal, self.mark));
                // Between blocks, a line break needs a paragraph, which the reader of HTML makes.
                let value = || html.literal.clone();
                return Ok(kind.map(|kind| match kind {
                    Kind::Break => Kind::Html { value: value() },
                    kind => kind,
                }));
            }
            NodeValue::HtmlInline(html) => return Ok(html_kind(&unmarked_html(html, self.mark))),
            NodeValue::MathBlock(math) if !math.closed => {
                self.warn(line, "`$$` without another to end it".into());
            }
            NodeValue::Paragraph => {
                if let Some(math) = only_math(node) {
                    return Ok(Some(math));
                }
            }
            _ => {}
        }
        if let Some(kind) = leaf(node, self.mark) {
            return Ok(Some(kind));
        }
        let children = self.children(node)?;
        container(&node.data().value, children)
            .map(Some)
            .ok_or_else(|| Error::Document {
                at: At::line(line),
                message: format!("unsupported syntax: {}", node.data().value.xml_node_name()),
            })
    }

    /// Only of what is likely a mistake, as most other fields are for other tools.
    fn warn_of_fields(&mut self, text: &str) -> Result<(), Error> {
        let Misplaced {
            design,
            on_error,
            plugins,
        } = read_front_matter(text)?;
        for (field, given) in [
            ("design", design),
            ("on_error", on_error),
            ("plugins", plugins),
        ] {
            if given.is_some() {
                let message =
                    format!("front matter: `{field}` is ignored, as it goes in the config");
                self.warn(line_of(field, text), message);
            }
        }
        Ok(())
    }

    fn warn(&mut self, line: usize, message: String) {
        self.warnings.push(Warning {
            at: At::line(line),
            message,
        });
    }
}

fn unmarked(text: &str, mark: Option<char>) -> String {
    mark.map_or_else(|| text.into(), |mark| text.replace(mark, "\\"))
}

/// HTML has no such `\` but before a variable, where it is ours.
fn unmarked_html(html: &str, mark: Option<char>) -> String {
    let Some(mark) = mark else {
        return html.into();
    };
    let before_two = format!("{mark}{{{{");
    let parts: Vec<_> = html
        .split(&before_two)
        .map(|part| unmarked(part, Some(mark)))
        .collect();
    parts.join(&before_two)
}

/// Nothing for only a comment. What is not a line break either is read with the rest of the document.
fn html_kind(html: &str) -> Option<Kind> {
    let trimmed = html.trim();
    if trimmed.starts_with("<!--") && trimmed.find("-->") == Some(trimmed.len() - 3) {
        return None;
    }
    let tag = trimmed.to_ascii_lowercase().replace([' ', '/'], "");
    Some(if tag == "<br>" {
        Kind::Break
    } else {
        Kind::Html { value: html.into() }
    })
}

/// What `$$...$$` holds when it is a paragraph of its own, as it then stands apart from any text.
fn only_math(paragraph: Source<'_>) -> Option<Kind> {
    let only = paragraph.first_child()?;
    if only.next_sibling().is_some() {
        return None;
    }
    match &only.data().value {
        NodeValue::Math(math) if math.display_math => Some(Kind::Math {
            value: math.literal.trim_matches('\n').into(),
        }),
        _ => None,
    }
}

fn leaf(node: Source<'_>, mark: Option<char>) -> Option<Kind> {
    Some(match &node.data().value {
        NodeValue::CodeBlock(code) => {
            let info = code.info.trim();
            let (lang, meta) = info.split_once(char::is_whitespace).unwrap_or((info, ""));
            let value = &code.literal;
            Kind::Code {
                lang: some(lang),
                meta: some(meta.trim()),
                value: value.strip_suffix('\n').unwrap_or(value).into(),
            }
        }
        NodeValue::ThematicBreak(_) => Kind::ThematicBreak,
        NodeValue::FootnoteReference(footnote) => Kind::FootnoteReference {
            identifier: name_of_note(&footnote.name),
        },
        NodeValue::Text(text) => Kind::Text {
            value: text.to_string(),
        },
        NodeValue::SoftBreak => Kind::Text { value: "\n".into() },
        NodeValue::LineBreak => Kind::Break,
        NodeValue::Code(code) => Kind::InlineCode {
            value: code.literal.clone(),
        },
        NodeValue::Math(math) => Kind::InlineMath {
            value: math.literal.clone(),
        },
        NodeValue::MathBlock(math) => Kind::Math {
            value: math.literal.trim_end_matches('\n').into(),
        },
        NodeValue::Image(image) => Kind::Image {
            url: image.url.clone(),
            title: some(&image.title),
            alt: some(&plain_text(node, mark)),
        },
        _ => return None,
    })
}

fn container(value: &NodeValue, children: Vec<Node>) -> Option<Kind> {
    Some(match value {
        NodeValue::BlockQuote => Kind::Blockquote { children },
        NodeValue::List(list) => {
            let ordered = list.list_type == ListType::Ordered;
            Kind::List {
                ordered,
                start: ordered.then_some(list.start),
                spread: !list.tight,
                children,
            }
        }
        NodeValue::Item(_) => Kind::ListItem {
            checked: None,
            children,
        },
        NodeValue::TaskItem(task) => Kind::ListItem {
            checked: Some(task.symbol.is_some()),
            children,
        },
        NodeValue::Paragraph => Kind::Paragraph { children },
        NodeValue::Heading(heading) => Kind::Heading {
            depth: heading.level,
            children,
        },
        NodeValue::FootnoteDefinition(footnote) => Kind::FootnoteDefinition {
            identifier: name_of_note(&footnote.name),
            children,
        },
        NodeValue::Table(table) => Kind::Table {
            align: table.alignments.iter().copied().map(align).collect(),
            children,
        },
        NodeValue::TableRow(_) => Kind::TableRow { children },
        NodeValue::TableCell => Kind::TableCell { children },
        NodeValue::Emph(_) => Kind::Emphasis { children },
        NodeValue::Strong(_) => Kind::Strong { children },
        NodeValue::Strikethrough(_) => Kind::Delete { children },
        NodeValue::Link(target) => Kind::Link {
            url: target.url.clone(),
            title: some(&target.title),
            children,
        },
        _ => return None,
    })
}

fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.into())
}

fn align(align: TableAlignment) -> Option<Align> {
    match align {
        TableAlignment::None => None,
        TableAlignment::Left => Some(Align::Left),
        TableAlignment::Center => Some(Align::Center),
        TableAlignment::Right => Some(Align::Right),
    }
}

fn plain_text(node: Source<'_>, mark: Option<char>) -> String {
    node.descendants()
        .filter_map(|node| match &node.data().value {
            NodeValue::Text(text) => Some(text.to_string()),
            NodeValue::Code(code) => Some(match mark {
                // As it is not to change, unlike the rest.
                Some(mark) => {
                    unmarked(&code.literal, Some(mark)).replace("{{", &format!("{{{mark}{{"))
                }
                None => code.literal.clone(),
            }),
            NodeValue::Math(math) => Some(math.literal.clone()),
            NodeValue::SoftBreak | NodeValue::LineBreak => Some(" ".into()),
            _ => None,
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "`author` and `authors` take a name, a table with a `name`, or a list of those"
)]
enum Authors {
    One(Author),
    Many(Vec<Author>),
}

impl Authors {
    fn names(self) -> Vec<String> {
        let authors = match self {
            Self::One(author) => vec![author],
            Self::Many(authors) => authors,
        };
        let names = authors.into_iter().map(|author| match author {
            Author::Name(name) | Author::Described(Described(name)) => name,
        });
        names.collect()
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Author {
    Name(String),
    Described(Described),
}

/// The name of an author whom a table describes. Not from a struct, which a list could also be.
#[derive(Deserialize)]
#[serde(try_from = "BTreeMap<String, Value>")]
struct Described(String);

impl TryFrom<BTreeMap<String, Value>> for Described {
    type Error = &'static str;

    fn try_from(table: BTreeMap<String, Value>) -> Result<Self, Self::Error> {
        // In other tools, the key stands for somebody in another file.
        for field in ["name", "key"] {
            match table.get(field) {
                Some(Value::String(name)) if !name.trim().is_empty() => {
                    return Ok(Self(name.clone()));
                }
                None | Some(Value::Null | Value::String(_)) => {}
                Some(_) => break,
            }
        }
        Err("has no name")
    }
}

/// Other keys belong to other tools, so they are ignored.
#[derive(Default, Deserialize)]
#[serde(default)]
struct FrontMatter {
    title: Option<String>,
    subtitle: Option<String>,
    author: Option<Authors>,
    authors: Option<Spanned<Authors>>,
    date: Option<String>,
    lang: Option<String>,
    variables: BTreeMap<String, Option<String>>,
}

/// What does nothing in front matter.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Misplaced {
    design: Option<IgnoredAny>,
    on_error: Option<IgnoredAny>,
    plugins: Option<IgnoredAny>,
}

/// Accepts any keys, but nothing other than keys.
#[derive(Default, Deserialize)]
struct AnySettings {}

fn read_front_matter<T: Default + DeserializeOwned>(text: &str) -> Result<T, Error> {
    let yaml = text.trim().trim_start_matches("---");
    let yaml = yaml.strip_suffix("---").unwrap_or(yaml);
    if yaml.trim().is_empty() {
        return Ok(T::default());
    }
    // A snippet would show the document's content.
    let options = serde_saphyr::options! { with_snippet: false };
    serde_saphyr::from_str_with_options(yaml, options).map_err(|cause| Error::Document {
        at: At::line(
            cause
                .location()
                .and_then(|location| location.line().try_into().ok())
                .unwrap_or(1),
        ),
        message: format!(
            "front matter: {}{}",
            cause.without_snippet(),
            braces_hint(text, cause.location().map_or(1, |location| location.line()))
        ),
    })
}

/// That of a field in front matter, or the first if it is not at the start of one.
fn line_of(field: &str, text: &str) -> usize {
    let is_it = |line: &str| {
        let line = line.trim_start_matches([' ', '"', '\'']);
        let rest = line.strip_prefix(field);
        rest.is_some_and(|rest| rest.trim_start_matches([' ', '"', '\'']).starts_with(':'))
    };
    text.lines().position(is_it).map_or(1, |index| index + 1)
}

fn front_matter(text: &str) -> Result<Metadata, Error> {
    let error = |message: String| Error::Document {
        at: At::line(1),
        message: format!("front matter: {message}"),
    };
    let front: FrontMatter = read_front_matter(text)?;
    let date = front
        .date
        .map(|date| timestamp(&date).ok_or_else(|| error(not_a_date(&date))));
    let lang = front
        .lang
        .filter(|lang| !lang.is_empty())
        .map(|lang| language(&lang).ok_or_else(|| error(not_a_language(&lang))));
    Ok(Metadata {
        title: front.title,
        subtitle: front.subtitle,
        authors: authors(front.author, front.authors)?,
        date: date.transpose()?,
        lang: lang.transpose()?,
        variables: own_variables(front.variables).map_err(error)?,
    })
}

/// From whichever field has any.
fn authors(
    author: Option<Authors>,
    authors: Option<Spanned<Authors>>,
) -> Result<Vec<String>, Error> {
    let names = author.map_or_default(Authors::names);
    let Some(Spanned {
        value, referenced, ..
    }) = authors
    else {
        return Ok(names);
    };
    let others = value.names();
    if names.is_empty() || others.is_empty() {
        return Ok([names, others].concat());
    }
    Err(Error::Document {
        at: At::line(referenced.line().try_into().unwrap_or(1)),
        message: "front matter: `author` and `authors` mean the same; keep only one".into(),
    })
}

fn own_variables(given: BTreeMap<String, Option<String>>) -> Result<Values, String> {
    let read = given.into_iter().map(|(name, value)| {
        check_name(&name).map_err(|message| format!("variables: {message}"))?;
        let value = value.ok_or_else(|| format!("variables.{name}: has no value"))?;
        Ok((name, value))
    });
    read.collect()
}

pub(crate) fn not_a_date(text: &str) -> String {
    format!("{text:?} is not a date such as 2026-01-31")
}

pub(crate) fn not_a_language(text: &str) -> String {
    format!("{text:?} is not a language such as en-GB")
}

/// Checks only the form of a tag such as `en`, `en-GB` or `zh-Hans-CN`.
pub(crate) fn language(text: &str) -> Option<String> {
    let tag = text.replace('_', "-");
    let mut parts = tag.split('-');
    let is_language = parts.next().is_some_and(|part| {
        (2..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphabetic())
    });
    let is_part = |part: &str| {
        (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    (is_language && parts.all(is_part)).then_some(tag)
}

/// A date or time without a zone is taken as UTC, so the result does not depend on the computer.
pub(crate) fn timestamp(text: &str) -> Option<Timestamp> {
    text.parse().ok().or_else(|| {
        let time: civil::DateTime = text.parse().ok()?;
        TimeZone::UTC.to_timestamp(time).ok()
    })
}

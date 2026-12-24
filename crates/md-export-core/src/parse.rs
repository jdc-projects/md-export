use comrak::{
    Arena, Options,
    nodes::{ListType, Node as Source, NodeValue, TableAlignment},
    parse_document,
};
use jiff::{Timestamp, civil, tz::TimeZone};
use md_export_contract::{Align, Kind, Node, Point, Position};
use serde::Deserialize;

use crate::{Error, Warning};

/// Typst allows about 80 nested calls, and drawing a level takes up to two.
const MAX_DEPTH: usize = 32;

/// More could not fit on a page, and every short row is filled up to its table's width.
const MAX_COLUMNS: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub root: Node,
    pub metadata: Metadata,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub date: Option<Timestamp>,
    pub lang: Option<String>,
}

/// Reads Markdown as GitHub does, with optional front matter.
///
/// # Errors
/// If the front matter is not valid, the document is nested too deeply, or a table is too wide.
pub fn parse(markdown: &str, warnings: &mut Vec<Warning>) -> Result<Document, Error> {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options());
    check_size(root)?;
    let mut parser = Parser {
        metadata: Metadata::default(),
        warnings,
    };
    let root = Node {
        kind: Kind::Root {
            children: parser.children(root)?,
        },
        position: Some(position(root)),
    };
    Ok(Document {
        root,
        metadata: parser.metadata,
    })
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.front_matter_delimiter = Some("---".into());
    options.parse.leave_footnote_definitions = true;
    options.parse.sourcepos_chars = true;
    options
}

/// Walks without recursion, as the document may be nested deeply enough to exhaust the stack.
fn check_size(root: Source<'_>) -> Result<(), Error> {
    let too_deep = |line| Error::Document {
        line,
        message: format!("nested more than {MAX_DEPTH} levels deep"),
    };
    let mut pending = vec![(root, 0, false)];
    let mut deepest_note = 0;
    let mut deepest_reference = (0, 1);
    while let Some((node, depth, in_note)) = pending.pop() {
        let line = position(node).start.line;
        if depth > MAX_DEPTH {
            return Err(too_deep(line));
        }
        let value = &node.data().value;
        if let NodeValue::Table(table) = value
            && table.num_columns > MAX_COLUMNS
        {
            return Err(Error::Document {
                line,
                message: format!("table with more than {MAX_COLUMNS} columns"),
            });
        }
        if matches!(value, NodeValue::FootnoteReference(_)) {
            deepest_reference = deepest_reference.max((depth, line));
        }
        let in_note = in_note || matches!(value, NodeValue::FootnoteDefinition(_));
        if in_note {
            deepest_note = deepest_note.max(depth);
        }
        pending.extend(node.children().map(|child| (child, depth + 1, in_note)));
    }
    // A note is drawn where it is referred to.
    let (depth, line) = deepest_reference;
    if depth > 0 && depth + deepest_note > MAX_DEPTH {
        return Err(too_deep(line));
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
    metadata: Metadata,
    warnings: &'w mut Vec<Warning>,
}

impl Parser<'_> {
    fn children(&mut self, parent: Source<'_>) -> Result<Vec<Node>, Error> {
        let mut nodes: Vec<Node> = vec![];
        for child in parent.children() {
            let Some(kind) = self.kind(child)? else {
                continue;
            };
            let position = position(child);
            if let Kind::Text { value } = &kind
                && let Some(Node {
                    kind: Kind::Text { value: before },
                    position: Some(range),
                }) = nodes.last_mut()
            {
                before.push_str(value);
                range.end = position.end;
                continue;
            }
            nodes.push(Node {
                kind,
                position: Some(position),
            });
        }
        Ok(nodes)
    }

    /// `None` for what has no place in the tree.
    fn kind(&mut self, node: Source<'_>) -> Result<Option<Kind>, Error> {
        let line = position(node).start.line;
        match &node.data().value {
            NodeValue::FrontMatter(text) => {
                self.metadata = front_matter(text)?;
                return Ok(None);
            }
            NodeValue::HtmlBlock(html) => return Ok(self.html(&html.literal, line)),
            NodeValue::HtmlInline(html) => return Ok(self.html(html, line)),
            _ => {}
        }
        if let Some(kind) = leaf(node) {
            return Ok(Some(kind));
        }
        let children = self.children(node)?;
        container(&node.data().value, children)
            .map(Some)
            .ok_or_else(|| Error::Document {
                line,
                message: format!("unsupported syntax: {}", node.data().value.xml_node_name()),
            })
    }

    fn html(&mut self, html: &str, line: usize) -> Option<Kind> {
        let html = html.trim();
        let tag = html.to_ascii_lowercase().replace([' ', '/'], "");
        if tag == "<br>" {
            return Some(Kind::Break);
        }
        let only_comment = html.starts_with("<!--") && html.find("-->") == Some(html.len() - 3);
        if !only_comment {
            self.warnings.push(Warning {
                line: Some(line),
                message: format!("HTML is left out: {}", tag_name(html)),
            });
        }
        None
    }
}

/// Only the name, as the rest is the document's content.
fn tag_name(html: &str) -> String {
    let is_name = |c: &char| c.is_ascii_alphanumeric() || "</!-".contains(*c);
    let name: String = html.chars().take_while(is_name).take(30).collect();
    name + ">"
}

fn leaf(node: Source<'_>) -> Option<Kind> {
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
            identifier: footnote.name.to_lowercase(),
        },
        NodeValue::Text(text) => Kind::Text {
            value: text.to_string(),
        },
        NodeValue::SoftBreak => Kind::Text { value: "\n".into() },
        NodeValue::LineBreak => Kind::Break,
        NodeValue::Code(code) => Kind::InlineCode {
            value: code.literal.clone(),
        },
        NodeValue::Image(image) => Kind::Image {
            url: image.url.clone(),
            title: some(&image.title),
            alt: some(&plain_text(node)),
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
            identifier: footnote.name.to_lowercase(),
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

fn plain_text(node: Source<'_>) -> String {
    node.descendants()
        .filter_map(|node| match &node.data().value {
            NodeValue::Text(text) => Some(text.to_string()),
            NodeValue::Code(code) => Some(code.literal.clone()),
            NodeValue::SoftBreak | NodeValue::LineBreak => Some(" ".into()),
            _ => None,
        })
        .collect()
}

#[derive(Default, Deserialize)]
#[serde(untagged)]
enum Authors {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

/// Other keys belong to other tools, so they are ignored.
#[derive(Default, Deserialize)]
#[serde(default)]
struct FrontMatter {
    title: Option<String>,
    author: Authors,
    date: Option<String>,
    lang: Option<String>,
}

fn front_matter(text: &str) -> Result<Metadata, Error> {
    let error = |message: String| Error::Document {
        line: 1,
        message: format!("front matter: {message}"),
    };
    let yaml = text.trim().trim_start_matches("---");
    let yaml = yaml.strip_suffix("---").unwrap_or(yaml);
    if yaml.trim().is_empty() {
        return Ok(Metadata::default());
    }
    // A snippet would show the document's content.
    let options = serde_saphyr::options! { with_snippet: false };
    let front: FrontMatter =
        serde_saphyr::from_str_with_options(yaml, options).map_err(|cause| Error::Document {
            line: cause
                .location()
                .and_then(|location| location.line().try_into().ok())
                .unwrap_or(1),
            message: format!("front matter: {}", cause.without_snippet()),
        })?;
    let date = front.date.map(|date| {
        timestamp(&date).ok_or_else(|| error(format!("{date:?} is not a date such as 2026-01-31")))
    });
    let lang = front.lang.filter(|lang| !lang.is_empty()).map(|lang| {
        language(&lang).ok_or_else(|| error(format!("{lang:?} is not a language such as en-GB")))
    });
    Ok(Metadata {
        title: front.title,
        authors: match front.author {
            Authors::None => vec![],
            Authors::One(author) => vec![author],
            Authors::Many(authors) => authors,
        },
        date: date.transpose()?,
        lang: lang.transpose()?,
    })
}

/// Checks only the form of a tag such as `en`, `en-GB` or `zh-Hans-CN`.
fn language(text: &str) -> Option<String> {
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
fn timestamp(text: &str) -> Option<Timestamp> {
    text.parse().ok().or_else(|| {
        let time: civil::DateTime = text.parse().ok()?;
        TimeZone::UTC.to_timestamp(time).ok()
    })
}

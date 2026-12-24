use comrak::{
    Arena, Options,
    nodes::{ListType, Node as Source, NodeValue, TableAlignment},
    parse_document,
};
use jiff::{Timestamp, civil, tz::TimeZone};
use md_export_contract::{Align, Kind, Node, Point, Position};
use serde::Deserialize;

use crate::{Error, Warning};

/// Deeper documents risk exhausting the stack in this program, plugins and the PDF engine.
const MAX_DEPTH: usize = 100;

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
/// If the front matter is not valid, or the document is nested too deeply.
pub fn parse(markdown: &str, warnings: &mut Vec<Warning>) -> Result<Document, Error> {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options());
    check_depth(root)?;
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
fn check_depth(root: Source<'_>) -> Result<(), Error> {
    let mut pending = vec![(root, 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            return Err(Error::Document {
                line: position(node).start.line,
                message: format!("nested more than {MAX_DEPTH} levels deep"),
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
                message: format!(
                    "HTML is left out: {}",
                    html.lines().next().unwrap_or_default()
                ),
            });
        }
        None
    }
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
    let front: FrontMatter = serde_saphyr::from_str(yaml).map_err(|e| error(e.to_string()))?;
    let date = front.date.map(|date| {
        timestamp(&date).ok_or_else(|| error(format!("{date:?} is not a date such as 2026-01-31")))
    });
    Ok(Metadata {
        title: front.title,
        authors: match front.author {
            Authors::None => vec![],
            Authors::One(author) => vec![author],
            Authors::Many(authors) => authors,
        },
        date: date.transpose()?,
        lang: front.lang,
    })
}

/// A date or time without a zone is taken as UTC, so the result does not depend on the computer.
fn timestamp(text: &str) -> Option<Timestamp> {
    text.parse().ok().or_else(|| {
        let time: civil::DateTime = text.parse().ok()?;
        TimeZone::UTC.to_timestamp(time).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(markdown: &str) -> (Document, Vec<String>) {
        let mut warnings = vec![];
        let document = parse(markdown, &mut warnings).unwrap();
        let lines = warnings.iter().map(ToString::to_string).collect();
        (document, lines)
    }

    #[test]
    fn front_matter_becomes_metadata() {
        for (yaml, date) in [
            ("2026-01-31", "2026-01-31T00:00:00Z"),
            ("2026-01-31T09:30:00", "2026-01-31T09:30:00Z"),
            ("2026-01-31T09:30:00+02:00", "2026-01-31T07:30:00Z"),
        ] {
            let text = format!(
                "---\ntitle: A\nauthor: [B, C]\ndate: {yaml}\nlang: en-GB\nother: 1\n---\n\nHi"
            );
            let (document, warnings) = read(&text);
            assert_eq!(document.metadata.date.unwrap().to_string(), date);
            assert_eq!(document.metadata.title.as_deref(), Some("A"));
            assert_eq!(document.metadata.authors, ["B", "C"]);
            assert_eq!(document.metadata.lang.as_deref(), Some("en-GB"));
            assert_eq!(document.root.children().len(), 1);
            assert_eq!(warnings, Vec::<String>::new());
        }
        assert_eq!(read("---\nauthor: B\n---\n").0.metadata.authors, ["B"]);
        assert_eq!(read("---\n---\n\nHi").0.metadata, Metadata::default());
    }

    #[test]
    fn bad_front_matter_is_an_error() {
        for yaml in ["title: [", "date: soon", "title: {a: 1}"] {
            let error = parse(&format!("---\n{yaml}\n---\n"), &mut vec![]).unwrap_err();
            assert!(
                error.to_string().starts_with("line 1: front matter"),
                "{error}"
            );
        }
    }

    #[test]
    fn html_is_left_out_with_a_warning_unless_harmless() {
        let (document, warnings) =
            read("a<br>b<BR />c <!-- note --> <b>d</b>\n\n<!-- a\nb -->\n\n<div>\nx\n</div>\n");
        let breaks = document.root.children()[0]
            .children()
            .iter()
            .filter(|node| node.kind == Kind::Break);
        assert_eq!(breaks.count(), 2);
        assert_eq!(
            warnings,
            [
                "line 1: HTML is left out: <b>",
                "line 1: HTML is left out: </b>",
                "line 6: HTML is left out: <div>",
            ]
        );
        let (_, warnings) = read("<!-- a --><script>x</script><!-- b -->\n");
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash() {
        for text in [
            ">".repeat(50_000) + "a",
            format!("ok\n\n{}a", "> ".repeat(MAX_DEPTH + 1)),
        ] {
            let error = parse(&text, &mut vec![]).unwrap_err();
            assert!(error.to_string().contains("nested more than"), "{error}");
        }
    }

    #[test]
    fn lines_and_soft_breaks_are_kept() {
        let (document, _) = read("# é *b*\n\none\ntwo\n");
        let paragraph = &document.root.children()[1];
        assert_eq!(paragraph.position.unwrap().start.line, 3);
        assert!(
            matches!(&paragraph.children()[0].kind, Kind::Text { value } if value == "one\ntwo")
        );
    }
}

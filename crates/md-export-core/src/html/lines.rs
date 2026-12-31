//! Fits blocks where only lines of text can be, as in the cell of a table.

use md_export_contract::{FIGURE, Kind, Node};

use super::{places, read::Reader, tidy::join};
use crate::{At, pages};

impl Reader<'_> {
    /// Each block starts on a line of its own.
    pub(super) fn lines(&mut self, blocks: Vec<Node>) -> Vec<Node> {
        let mut lines = vec![];
        let mut names = vec![];
        for mut block in blocks {
            let position = block.position;
            names.append(&mut places::take(&mut block));
            let mut line = self.line(block);
            let Some(first) = line.first_mut() else {
                continue;
            };
            places::add(first, std::mem::take(&mut names));
            if !lines.is_empty() {
                lines.push(Node {
                    kind: Kind::Break,
                    position,
                    data: None,
                });
            }
            lines.extend(line);
        }
        self.waiting.append(&mut names);
        lines
    }

    fn line(&mut self, mut block: Node) -> Vec<Node> {
        let new = |kind| Node {
            kind,
            position: block.position,
            data: None,
        };
        let is_page = pages::is_mark(&block);
        let what = match &mut block.kind {
            Kind::Paragraph { .. } if is_page => {
                self.push_warning(pages::misplaced(block.data.as_ref(), At::node(&block)));
                return vec![];
            }
            Kind::Paragraph { children } => return std::mem::take(children),
            Kind::Heading { children, .. } => {
                let children = std::mem::take(children);
                return vec![new(Kind::Strong { children })];
            }
            Kind::ThematicBreak => return vec![],
            Kind::Math { value } => {
                let value = std::mem::take(value);
                return vec![new(Kind::InlineMath { value })];
            }
            Kind::ContainerDirective { name, children, .. } if name == FIGURE => {
                let children = std::mem::take(children);
                return self.lines(children);
            }
            Kind::List { .. } => "a list",
            Kind::Blockquote { .. } => "a quote",
            Kind::Code { .. } => "a code block",
            Kind::Table { .. } => "a table",
            Kind::ContainerDirective { .. } => "a <details>",
            _ => return vec![block],
        };
        let message =
            format!("{what} becomes lines of text, as nothing else fits in a cell or heading");
        self.warn(block.position, message);
        match block.kind {
            Kind::List {
                start, children, ..
            } => self.items(start, children),
            Kind::Blockquote { children } | Kind::ContainerDirective { children, .. } => {
                self.lines(children)
            }
            Kind::Code { value, .. } => {
                let lines = value.lines().map(|line| {
                    let value = line.to_owned();
                    new(Kind::Paragraph {
                        children: vec![new(Kind::InlineCode { value })],
                    })
                });
                self.lines(lines.collect())
            }
            Kind::Table { children, .. } => self.rows(children),
            _ => vec![],
        }
    }

    fn items(&mut self, start: Option<usize>, items: Vec<Node>) -> Vec<Node> {
        let items = items.into_iter().enumerate().map(|(index, mut item)| {
            let marker = match start {
                Some(start) => format!("{}. ", start.saturating_add(index)),
                None => "\u{2022} ".into(),
            };
            let blocks = item.children_mut().map(std::mem::take);
            let mut line = vec![Node {
                kind: Kind::Text { value: marker },
                position: item.position,
                data: None,
            }];
            line.extend(self.lines(blocks.unwrap_or_default()));
            places::add(&mut line[0], places::take(&mut item));
            join(&mut line);
            paragraph(line)
        });
        let items = items.collect();
        self.lines(items)
    }

    fn rows(&mut self, rows: Vec<Node>) -> Vec<Node> {
        let rows = rows.into_iter().map(|mut row| {
            let mut line = vec![];
            let mut names = places::take(&mut row);
            for mut cell in row.children_mut().map_or_default(std::mem::take) {
                let between = (!line.is_empty()).then(|| Node {
                    kind: Kind::Text {
                        value: " | ".into(),
                    },
                    position: cell.position,
                    data: None,
                });
                line.extend(between);
                names.append(&mut places::take(&mut cell));
                let mut children = cell.children_mut().map_or_default(std::mem::take);
                let first = children.iter_mut().take(1);
                first.for_each(|first| places::add(first, std::mem::take(&mut names)));
                line.extend(children);
            }
            join(&mut line);
            let mut line = paragraph(line);
            places::add_last(&mut line, names);
            line
        });
        self.lines(rows.collect())
    }
}

fn paragraph(children: Vec<Node>) -> Node {
    Node {
        position: children.first().and_then(|child| child.position),
        kind: Kind::Paragraph { children },
        data: None,
    }
}

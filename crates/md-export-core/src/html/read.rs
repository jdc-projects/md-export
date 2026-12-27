//! Makes nodes of the elements.

use md_export_contract::{Data, Kind, Node, Position, Width};

use super::{
    feed::SOURCE,
    tidy::{collapsed, join, tidy},
    tree::Element,
};
use crate::{
    At, Error, Warning,
    transform::{LARGEST_IMAGE, LARGEST_START},
};

pub(super) struct Reader<'a> {
    pub(super) elements: &'a [Element],
    /// The nodes that elements stand for.
    sources: &'a [Node],
    /// What the blocks being read are inside of but cannot be in the tree, so that each of their lines is: a link around
    /// a heading becomes a link in it.
    open: Vec<Kind>,
    is_code: bool,
    warnings: &'a mut Vec<Warning>,
    pub(super) failed: Option<Error>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(
        elements: &'a [Element],
        sources: &'a [Node],
        warnings: &'a mut Vec<Warning>,
    ) -> Self {
        Self {
            elements,
            sources,
            open: vec![],
            is_code: false,
            warnings,
            failed: None,
        }
    }

    pub(super) fn read(mut self) -> Result<Vec<Node>, Error> {
        // The parser puts everything in an element of its own.
        let root = self.element(0).children.first();
        let root = root.map_or(&[][..], |root| &self.element(*root).children);
        let blocks = self.blocks(root);
        self.failed.map_or(Ok(blocks), Err)
    }

    fn element(&self, id: usize) -> &'a Element {
        &self.elements[id]
    }

    pub(super) fn warn(&mut self, position: Option<Position>, message: String) {
        self.warnings.push(Warning {
            at: At::line(position.map_or(1, |position| position.start.line)),
            message,
        });
    }

    pub(super) fn blocks(&mut self, ids: &[usize]) -> Vec<Node> {
        let elements = self.elements;
        let mut blocks = vec![];
        for part in ids
            .chunk_by(|one, other| !elements[*one].has_block && !elements[*other].has_block)
            .collect::<Vec<_>>()
        {
            if elements[part[0]].has_block {
                self.block(part[0], &mut blocks);
            } else {
                blocks.extend(self.paragraph(part));
            }
        }
        blocks
    }

    fn paragraph(&mut self, ids: &[usize]) -> Option<Node> {
        let mut nodes = self.inline_all(ids);
        tidy(&mut nodes);
        // A browser draws nothing for one that ends a line which has something in it.
        if nodes.len() > 1 && nodes.last()?.kind == Kind::Break {
            nodes.pop();
        }
        let first = nodes.first()?.position;
        let last = nodes.last()?.position;
        let position = first.zip(last).map(|(first, last)| Position {
            start: first.start,
            end: last.end,
        });
        let new = |kind| Node {
            kind,
            position,
            data: None,
        };
        for around in self.open.iter().rev() {
            nodes = vec![new(with_children(around, nodes))];
        }
        Some(new(Kind::Paragraph { children: nodes }))
    }

    fn block(&mut self, id: usize, blocks: &mut Vec<Node>) {
        let element = self.element(id);
        let children = &element.children;
        let node = |kind| Node {
            kind,
            position: Some(element.position),
            data: None,
        };
        blocks.extend(match element.name() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.heading(element),
            "hr" => Some(node(Kind::ThematicBreak)),
            "blockquote" => {
                let children = self.blocks(children);
                (!children.is_empty()).then(|| node(Kind::Blockquote { children }))
            }
            "ul" | "ol" | "menu" | "dir" => self.list(element),
            "li" => {
                let item = self.item(element);
                Some(node(Kind::List {
                    ordered: false,
                    start: None,
                    spread: false,
                    children: vec![item],
                }))
            }
            "pre" => self.source(element).or_else(|| self.code(element)),
            "table" => return self.table(element, blocks),
            _ => return blocks.extend(self.within(element, |reader| reader.blocks(children))),
        });
    }

    /// Reads what is in an element that belongs in a line.
    fn within<T>(&mut self, element: &Element, read: impl FnOnce(&mut Self) -> T) -> T {
        let is_code = self.is_code;
        self.is_code |= is_code_name(element.name());
        let around = self.new_style(element);
        let is_new = around.is_some();
        self.open.extend(around);
        let result = read(self);
        if is_new {
            self.open.pop();
        }
        self.is_code = is_code;
        result
    }

    fn heading(&mut self, element: &Element) -> Option<Node> {
        let depth = element.name().as_bytes().last()? - b'0';
        let blocks = self.blocks(&element.children);
        let mut children = self.lines(blocks);
        let is_break = |node: Option<&Node>| node.is_some_and(|node| node.kind == Kind::Break);
        while is_break(children.last()) {
            children.pop();
        }
        let breaks = children.iter().take_while(|node| is_break(Some(node)));
        children.drain(..breaks.count());
        (!children.is_empty()).then_some(Node {
            kind: Kind::Heading { depth, children },
            position: Some(element.position),
            data: None,
        })
    }

    fn list(&mut self, element: &Element) -> Option<Node> {
        let source = self.source(element);
        let mut items: Vec<Node> = vec![];
        let elements = self.elements;
        let is_item = |id: &usize| elements[*id].name() == "li";
        for part in element
            .children
            .chunk_by(|one, other| !is_item(one) && !is_item(other))
        {
            if is_item(&part[0]) {
                items.push(self.item(self.element(part[0])));
                continue;
            }
            // Often a list that belongs in the item before.
            let blocks = self.blocks(part);
            match items.last_mut().and_then(Node::children_mut) {
                _ if blocks.is_empty() => {}
                Some(before) => before.extend(blocks),
                None => items.push(Node {
                    position: blocks[0].position,
                    kind: Kind::ListItem {
                        checked: None,
                        children: blocks,
                    },
                    data: None,
                }),
            }
        }
        if items.is_empty() {
            return None;
        }
        let kind = source.map_or_else(|| self.new_list(element), |source| source.kind);
        Some(Node {
            kind: with_children(&kind, items),
            position: Some(element.position),
            data: None,
        })
    }

    fn new_list(&self, element: &Element) -> Kind {
        let is_paragraph = |id: &usize| self.element(*id).name() == "p";
        let mut items = element.children.iter().map(|id| self.element(*id));
        let ordered = element.name() == "ol";
        let start = element.attribute("start");
        let start = start.and_then(|start| start.trim_ascii().parse().ok());
        Kind::List {
            ordered,
            start: ordered.then(|| start.filter(|start| *start <= LARGEST_START).unwrap_or(1)),
            spread: items.any(|item| item.name() == "li" && item.children.iter().any(is_paragraph)),
            children: vec![],
        }
    }

    fn item(&mut self, element: &Element) -> Node {
        let children = self.blocks(&element.children);
        let kind = self.source(element).map_or(
            Kind::ListItem {
                checked: None,
                children: vec![],
            },
            |source| source.kind,
        );
        Node {
            kind: with_children(&kind, children),
            position: Some(element.position),
            data: None,
        }
    }

    fn code(&mut self, element: &Element) -> Option<Node> {
        let value = self.text(&element.children);
        let value = value.strip_suffix('\n').unwrap_or(&value);
        let lang = element.attribute("lang").map(str::trim_ascii);
        (!value.trim_ascii().is_empty()).then(|| Node {
            kind: Kind::Code {
                lang: lang.filter(|lang| !lang.is_empty()).map(Into::into),
                meta: None,
                value: value.into(),
            },
            position: Some(element.position),
            data: None,
        })
    }

    /// Only the words, with a warning if there is more to them.
    fn text(&mut self, ids: &[usize]) -> String {
        let mut text = String::new();
        for id in ids {
            let element = self.element(*id);
            let words = self.source(element).and_then(|source| words(source.kind));
            text += &match (element.name(), words) {
                (_, Some(words)) => words,
                ("", _) => element.text.to_string(),
                ("br", _) => "\n".into(),
                ("img", _) => element.attribute("alt").unwrap_or_default().into(),
                (name, _) => {
                    self.warn_of_style(name, element);
                    self.text(&element.children)
                }
            };
        }
        text
    }

    fn warn_of_style(&mut self, name: &str, element: &Element) {
        if !is_code_name(name) && self.new_style(element).is_some() {
            let message = format!("HTML is left out: <{name}> in <pre>");
            self.warn(Some(element.position), message);
        }
    }

    fn inline_all(&mut self, ids: &[usize]) -> Vec<Node> {
        ids.iter().flat_map(|id| self.inline(*id)).collect()
    }

    fn inline(&mut self, id: usize) -> Vec<Node> {
        let element = self.element(id);
        if let Some(source) = self.source(element) {
            return vec![match source.kind {
                Kind::Text { value } if self.is_code => Node {
                    kind: Kind::InlineCode { value },
                    ..source
                },
                _ => source,
            }];
        }
        let node = |kind| Node {
            kind,
            position: Some(element.position),
            data: None,
        };
        match element.name() {
            "" if self.is_code => vec![node(Kind::InlineCode {
                value: collapsed(&element.text).replace('\n', " "),
            })],
            "" => vec![node(Kind::Text {
                value: element.text.to_string(),
            })],
            "br" => vec![node(Kind::Break)],
            "img" => self.image(element).into_iter().collect(),
            name => {
                let starts_code = is_code_name(name) && !self.is_code;
                let around = self.new_style(element);
                let mut children =
                    self.within(element, |reader| reader.inline_all(&element.children));
                if starts_code {
                    join_code(&mut children);
                }
                match around {
                    Some(around) => vec![node(with_children(&around, children))],
                    None => children,
                }
            }
        }
    }

    fn image(&mut self, element: &Element) -> Option<Node> {
        let text = |name| element.attribute(name).filter(|text| !text.is_empty());
        let alt = text("alt").map(String::from);
        let position = Some(element.position);
        let Some(url) = text("src")
            .map(str::trim_ascii)
            .filter(|url| !url.is_empty())
        else {
            self.warn(position, "HTML is left out: <img> without `src`".into());
            return alt.map(|value| Node {
                kind: Kind::Text { value },
                position,
                data: None,
            });
        };
        let size = |name| element.attribute(name).and_then(size);
        let data = Data {
            width: size("width").map(|(size, is_percent)| {
                if is_percent {
                    Width::Percent { percent: size }
                } else {
                    Width::Pixels(size)
                }
            }),
            // A browser has nothing to take a part of.
            height: size("height").and_then(|(size, is_percent)| (!is_percent).then_some(size)),
            ..Data::default()
        };
        Some(Node {
            kind: Kind::Image {
                url: url.into(),
                title: text("title").map(Into::into),
                alt,
            },
            position,
            data: (data != Data::default()).then_some(data),
        })
    }

    /// The node that an element stands for, without its children.
    pub(super) fn source(&self, element: &Element) -> Option<Node> {
        let number: usize = element.attribute(SOURCE)?.parse().ok()?;
        self.sources.get(number).cloned()
    }

    /// What an element makes of its line, unless it is so already.
    fn new_style(&self, element: &Element) -> Option<Kind> {
        let children = vec![];
        let style = match element.name() {
            "b" | "strong" => Kind::Strong { children },
            "i" | "em" | "cite" | "dfn" | "var" => Kind::Emphasis { children },
            "s" | "strike" | "del" => Kind::Delete { children },
            "a" => Kind::Link {
                url: element.attribute("href")?.trim_ascii().into(),
                title: element
                    .attribute("title")
                    .filter(|title| !title.is_empty())
                    .map(Into::into),
                children,
            },
            _ => return None,
        };
        let mut open = self.open.iter();
        open.all(|open| open.name() != style.name())
            .then_some(style)
    }

    pub(super) fn within_strong<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.open.len();
        self.open.push(Kind::Strong { children: vec![] });
        let result = read(self);
        self.open.truncate(before);
        result
    }
}

/// Those of a node that cannot have others inside.
fn words(kind: Kind) -> Option<String> {
    match kind {
        Kind::Text { value }
        | Kind::InlineCode { value }
        | Kind::Code { value, .. }
        | Kind::Math { value }
        | Kind::InlineMath { value } => Some(value),
        Kind::Image { alt, .. } => Some(alt.unwrap_or_default()),
        _ => None,
    }
}

fn is_code_name(name: &str) -> bool {
    matches!(name, "code" | "tt" | "samp")
}

fn with_children(kind: &Kind, children: Vec<Node>) -> Kind {
    let mut node = Node {
        kind: kind.clone(),
        position: None,
        data: None,
    };
    if let Some(inside) = node.children_mut() {
        *inside = children;
    }
    node.kind
}

/// What one element holds is drawn as one piece of code.
fn join_code(nodes: &mut Vec<Node>) {
    nodes.dedup_by(|node, before| match (&node.kind, &mut before.kind) {
        (Kind::InlineCode { value }, Kind::InlineCode { value: before }) => {
            before.push_str(value);
            true
        }
        _ => false,
    });
    join(nodes);
}

/// As a browser reads one, with whether it is a percentage. Nothing is as large as none.
fn size(text: &str) -> Option<(f64, bool)> {
    let text = text.trim_ascii_start();
    let end = text.find(|character: char| !character.is_ascii_digit() && character != '.');
    let (number, rest) = text.split_at(end.unwrap_or(text.len()));
    let mut parts = number.split('.');
    let whole = parts.next()?;
    let number = format!("{whole}.{}", parts.next().unwrap_or("0"));
    let size: f64 = number.parse().ok()?;
    (size > 0.0).then_some((size.min(LARGEST_IMAGE), rest.starts_with('%')))
}

//! Makes nodes of the elements.

use std::mem;

use md_export_contract::{Align, Data, Kind, Node, Position, Style, Width};

use super::{
    feed::SOURCE,
    places,
    tidy::{collapsed, join, tidy},
    tree::Element,
};
use crate::{
    At, Error, Warning, captions,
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
    /// How the text being read looks.
    styles: Vec<Style>,
    /// Where the lines of the blocks being read are.
    pub(super) align: Option<Align>,
    /// Whether what was read of the element around has a `<kbd>`.
    has_key: bool,
    /// The names of places after which nothing is drawn yet.
    pub(super) waiting: Vec<String>,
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
            styles: vec![],
            align: None,
            has_key: false,
            waiting: vec![],
            warnings,
            failed: None,
        }
    }

    pub(super) fn read(mut self) -> Result<Vec<Node>, Error> {
        // The parser puts everything in an element of its own.
        let root = self.element(0).children.first();
        let root = root.map_or(&[][..], |root| &self.element(*root).children);
        let mut blocks = self.blocks(root);
        let names = mem::take(&mut self.waiting);
        match blocks.last_mut() {
            Some(last) => places::add_end(last, names),
            None if names.is_empty() => {}
            // For a file that becomes part of another.
            None => blocks.push(places::only_names(names)),
        }
        self.failed.map_or(Ok(blocks), Err)
    }

    fn element(&self, id: usize) -> &'a Element {
        &self.elements[id]
    }

    pub(super) fn push_warning(&mut self, warning: Warning) {
        self.warnings.push(warning);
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
        let left = places::settle(&mut nodes);
        self.waiting.extend(left);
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
        let mut paragraph = Node {
            data: self.align_data(),
            ..new(Kind::Paragraph { children: nodes })
        };
        places::add(&mut paragraph, mem::take(&mut self.waiting));
        Some(paragraph)
    }

    /// The first that it makes gets the names from before it.
    fn block(&mut self, id: usize, blocks: &mut Vec<Node>) {
        let mut names = mem::take(&mut self.waiting);
        names.extend_from_slice(&self.element(id).names);
        let start = blocks.len();
        self.unnamed_block(id, blocks);
        if let Some(first) = blocks.get_mut(start) {
            places::add(first, names);
        } else {
            names.append(&mut self.waiting);
            self.waiting = names;
        }
    }

    fn unnamed_block(&mut self, id: usize, blocks: &mut Vec<Node>) {
        let element = self.element(id);
        let children = &element.children;
        let node = |kind| Node {
            kind,
            position: Some(element.position),
            data: None,
        };
        let align = self.align;
        // That of a table is where it goes, not its text.
        let own = align_of(element).filter(|_| element.name() != "table");
        self.align = own.or(align);
        let block = match element.name() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.heading(element),
            "hr" => self
                .source(element) // which is where a page starts
                .or_else(|| Some(node(Kind::ThematicBreak))),
            "blockquote" => {
                let children = self.blocks(children);
                (!children.is_empty()).then(|| node(Kind::Blockquote { children }))
            }
            "details" => self.details(element),
            // Its markers would stay at the side.
            "ul" | "ol" | "menu" | "dir" => {
                self.align = None;
                self.list(element)
            }
            "li" => {
                let item = self.item(element);
                Some(node(Kind::List {
                    ordered: false,
                    start: None,
                    spread: false,
                    children: vec![item],
                }))
            }
            "pre" => {
                let code = self.source(element).or_else(|| self.code(element));
                // For what a transform makes of it.
                let data = self.align_data();
                code.map(|code| {
                    let mut code = Node { data, ..code };
                    places::add(&mut code, mem::take(&mut self.waiting));
                    code
                })
            }
            "table" => {
                self.table(element, blocks);
                None
            }
            "figure" => {
                self.figure(element, blocks);
                None
            }
            _ => {
                blocks.extend(self.within(element, |reader| reader.blocks(children)));
                None
            }
        };
        self.align = align;
        blocks.extend(block);
    }

    /// Reads what is in an element that belongs in a line.
    fn within<T>(&mut self, element: &Element, read: impl FnOnce(&mut Self) -> T) -> T {
        let is_code = self.is_code;
        self.is_code |= is_code_name(element.name());
        let around = self.new_style(element);
        let is_new = around.is_some();
        self.open.extend(around);
        let styles = self.styles.len();
        let style = style_of(element.name());
        let style = style.filter(|style| !self.styles.contains(style));
        self.styles.extend(style);
        let result = read(self);
        self.styles.truncate(styles);
        if is_new {
            self.open.pop();
        }
        self.is_code = is_code;
        result
    }

    fn figure(&mut self, element: &'a Element, blocks: &mut Vec<Node>) {
        let mut others = element.children.clone();
        let is_caption = |id: &usize| self.elements[*id].name() == "figcaption";
        let own = others.iter().position(is_caption);
        let own = own.map(|index| self.element(others.remove(index)));
        let inside = self.within(element, |reader| reader.blocks(&others));
        let caption = own.and_then(|own| self.caption(own));
        blocks.extend(captions::figure(inside, caption));
    }

    /// A paragraph of all that is in it.
    pub(super) fn caption(&mut self, element: &'a Element) -> Option<Node> {
        let blocks = self.blocks(&element.children);
        let children = self.lines(blocks);
        if children.is_empty() {
            self.waiting.extend_from_slice(&element.names);
            return None;
        }
        let mut caption = Node {
            kind: Kind::Paragraph { children },
            position: Some(element.position),
            data: self.align_data(),
        };
        if let Some(align) = align_of(element) {
            caption.data.get_or_insert_default().align = Some(align);
        }
        places::add(&mut caption, element.names.clone());
        Some(caption)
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
        // Links to anything in it lead to all of it.
        let names = places::take_all(&mut children);
        if children.is_empty() {
            self.waiting.extend(names);
            return None;
        }
        let mut heading = Node {
            kind: Kind::Heading { depth, children },
            position: Some(element.position),
            data: self.align_data(),
        };
        places::add(&mut heading, names);
        Some(heading)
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
                let element = self.element(part[0]);
                let mut item = self.item(element);
                places::add(&mut item, element.names.clone());
                items.push(item);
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
        let is_empty = children.is_empty();
        let mut item = Node {
            kind: with_children(&kind, children),
            position: Some(element.position),
            data: None,
        };
        if is_empty {
            places::add(&mut item, mem::take(&mut self.waiting));
        }
        item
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
            self.waiting.extend_from_slice(&element.names);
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
        let mut nodes = self.unnamed_inline(element);
        if !element.names.is_empty() {
            nodes.insert(0, places::mark(element.names.clone(), element.position));
        }
        nodes
    }

    fn unnamed_inline(&mut self, element: &'a Element) -> Vec<Node> {
        let style = (!self.styles.is_empty()).then(|| Data {
            style: self.styles.clone(),
            ..Data::default()
        });
        if let Some(source) = self.source(element) {
            let kind = match source.kind {
                Kind::Text { value } if self.is_code => Kind::InlineCode { value },
                kind => kind,
            };
            let is_text = matches!(kind, Kind::Text { .. } | Kind::InlineCode { .. });
            return vec![Node {
                kind,
                data: style.filter(|_| is_text),
                ..source
            }];
        }
        let node = |kind| Node {
            kind,
            position: Some(element.position),
            data: None,
        };
        match element.name() {
            "" => {
                let kind = if self.is_code {
                    let value = collapsed(&element.text).replace('\n', " ");
                    Kind::InlineCode { value }
                } else {
                    let value = element.text.to_string();
                    Kind::Text { value }
                };
                vec![Node {
                    data: style,
                    ..node(kind)
                }]
            }
            "br" => vec![node(Kind::Break)],
            "img" => self.image(element).into_iter().collect(),
            name => {
                let is_piece = is_code_name(name) || name == "kbd";
                let around = self.new_style(element);
                let had_key = mem::take(&mut self.has_key);
                let mut children =
                    self.within(element, |reader| reader.inline_all(&element.children));
                if is_piece && !self.has_key {
                    let names = places::take_all(&mut children);
                    join_piece(&mut children);
                    self.join_key(&mut children, element);
                    let mark = (!names.is_empty()).then(|| places::mark(names, element.position));
                    children.splice(0..0, mark);
                }
                self.has_key |= had_key || name == "kbd";
                match around {
                    Some(Kind::Link { .. }) if children.is_empty() => children,
                    Some(around) => vec![node(with_children(&around, children))],
                    None => children,
                }
            }
        }
    }

    /// One in several styles would be drawn as several keys, so it has none.
    fn join_key(&self, nodes: &mut Vec<Node>, element: &Element) {
        let mut value = String::new();
        let is_split = element.name() == "kbd" && nodes.len() > 1;
        if is_split && nodes.iter().all(|node| add_words(node, &mut value)) {
            let style = [&self.styles[..], &[Style::Kbd]].concat();
            *nodes = vec![Node {
                kind: Kind::Text { value },
                position: Some(element.position),
                data: Some(Data {
                    style,
                    ..Data::default()
                }),
            }];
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

    fn align_data(&self) -> Option<Data> {
        self.align.map(|align| Data {
            align: Some(align),
            ..Data::default()
        })
    }

    pub(super) fn within_strong<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.open.len();
        let style = Kind::Strong { children: vec![] };
        if self.open.iter().all(|open| open.name() != style.name()) {
            self.open.push(style);
        }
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

pub(super) fn align_of(element: &Element) -> Option<Align> {
    let align = element.attribute("align")?.trim_ascii();
    match align.to_ascii_lowercase().as_str() {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        _ => None,
    }
}

fn style_of(name: &str) -> Option<Style> {
    match name {
        "sub" => Some(Style::Sub),
        "sup" => Some(Style::Sup),
        "kbd" => Some(Style::Kbd),
        "mark" => Some(Style::Mark),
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

/// What one element holds is drawn as one piece of code, or one key.
fn join_piece(nodes: &mut Vec<Node>) {
    nodes.dedup_by(|node, before| {
        let is_same = node.data == before.data;
        match (&node.kind, &mut before.kind) {
            (Kind::InlineCode { value }, Kind::InlineCode { value: before })
            | (Kind::Text { value }, Kind::Text { value: before })
                if is_same =>
            {
                before.push_str(value);
                true
            }
            _ => false,
        }
    });
    join(nodes);
}

/// Gives whether there is nothing but words in it.
fn add_words(node: &Node, words: &mut String) -> bool {
    match &node.kind {
        Kind::Text { value } | Kind::InlineCode { value } => words.push_str(value),
        Kind::Strong { children } | Kind::Emphasis { children } | Kind::Delete { children } => {
            return children.iter().all(|child| add_words(child, words));
        }
        _ => return false,
    }
    true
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

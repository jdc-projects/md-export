//! Gives the parser the Markdown as the HTML that it would become, and the HTML between as it is.

use std::cell::{Cell, RefCell};

use html5ever::{
    Attribute, LocalName, QualName,
    interface::TreeSink,
    tendril::StrTendril,
    tokenizer::{
        BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
    },
    tree_builder::{TreeBuilder, TreeBuilderOpts},
};
use md_export_contract::{Kind, Node, Point, Position};

use super::{
    names::{Role, role},
    tree::{Element, Tree, too_deep},
};
use crate::{At, Error, Warning, limits, pages};

/// The number of the node that an element stands for. No document can set it, as only `attributes` pass.
pub(super) const SOURCE: &str = "source";

/// The attributes that count. Others would let elements that are never ended pile up, as the parser opens those that
/// differ again in each paragraph after.
fn attributes(name: &str) -> &'static [&'static str] {
    match name {
        "a" => &["href", "title"],
        "img" => &["src", "alt", "title", "width", "height"],
        "ol" => &["start"],
        "pre" => &["lang"],
        "details" => &["open"],
        "td" | "th" => &["colspan", "rowspan", "align"],
        "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "table" | "tr" | "figure"
        | "figcaption" | "caption" => &["align"],
        _ => &[],
    }
}

/// Those that links may lead to an element by.
fn names(tag: &Tag) -> Vec<String> {
    let value = |name: &str| {
        let mut attributes = tag.attrs.iter();
        let found = attributes.find(|attribute| &*attribute.name.local == name)?;
        let is_usable = (1..=limits::NAME).contains(&found.value.len());
        is_usable.then(|| found.value.to_string())
    };
    let mut names: Vec<_> = value("id").into_iter().collect();
    if &*tag.name == "a" {
        names.extend(value("name").filter(|name| !names.contains(name)));
    }
    names
}

pub(super) struct Part {
    pub(super) elements: Vec<Element>,
    /// The nodes that elements stand for, without their children.
    pub(super) sources: Vec<Node>,
    /// The definitions of footnotes, still as they were.
    pub(super) notes: Vec<Node>,
}

pub(super) struct Feeder<'w> {
    builder: TreeBuilder<usize, Tree>,
    sources: RefCell<Vec<Node>>,
    notes: Vec<Node>,
    /// How many tables of the document's own HTML are open.
    tables: Cell<usize>,
    /// The element that is being left out with all that is in it.
    hidden: RefCell<Option<LocalName>>,
    warnings: RefCell<&'w mut Vec<Warning>>,
    /// Whether the row of a table is its first.
    is_header: bool,
    /// Whether what is read is in a line, and not a block.
    is_in_line: bool,
}

impl<'w> Feeder<'w> {
    pub(super) fn new(warnings: &'w mut Vec<Warning>) -> Self {
        let options = TreeBuilderOpts::default();
        Self {
            builder: TreeBuilder::new_for_fragment(Tree::new(), Tree::START, None, options),
            sources: RefCell::default(),
            notes: vec![],
            tables: Cell::new(0),
            hidden: RefCell::default(),
            warnings: RefCell::new(warnings),
            is_header: false,
            is_in_line: false,
        }
    }

    pub(super) fn finish(self) -> Part {
        let _ = self.builder.process_token(Token::EOFToken, 1);
        self.builder.end();
        Part {
            elements: self.builder.sink.finish(),
            sources: self.sources.into_inner(),
            notes: self.notes,
        }
    }

    pub(super) fn add(&mut self, node: Node) -> Result<(), Error> {
        let start = Point { line: 1, column: 1 };
        let position = node.position.unwrap_or(Position { start, end: start });
        match node.kind {
            Kind::Html { value } => {
                self.html(&value, position)?;
                if !self.is_in_line {
                    self.hidden.take();
                }
            }
            Kind::FootnoteDefinition { .. } => self.notes.push(node),
            _ if pages::is_mark(&node) => {
                self.mark(node, position);
            }
            Kind::Paragraph { .. } | Kind::Heading { .. } | Kind::TableCell { .. } => {
                self.is_in_line = true;
                self.element(node, position)?;
                self.is_in_line = false;
                // What is hidden may never end, and must not take the rest of the document with it.
                self.hidden.take();
            }
            Kind::Text { ref value } if value.trim_ascii().is_empty() => {
                self.send(Token::CharacterTokens(value.as_str().into()), position);
            }
            _ => self.element(node, position)?,
        }
        self.check_depth(position.start)
    }

    fn element(&mut self, mut node: Node, position: Position) -> Result<(), Error> {
        let name = self.name(&node.kind);
        let children = node.children_mut().map_or_default(std::mem::take);
        let attributes = match &node.kind {
            Kind::Link { url, title, .. } if name == "a" => {
                let title = title.as_deref().map(|title| attribute("title", title));
                [attribute("href", url)].into_iter().chain(title).collect()
            }
            Kind::Paragraph { .. }
            | Kind::Heading { .. }
            | Kind::Blockquote { .. }
            | Kind::Emphasis { .. }
            | Kind::Strong { .. }
            | Kind::Delete { .. }
            | Kind::TableRow { .. }
            | Kind::TableCell { .. }
            | Kind::ThematicBreak
            | Kind::Break => vec![],
            _ => {
                vec![self.source(node)]
            }
        };
        self.tag(TagKind::StartTag, name, attributes, position);
        for child in children {
            self.add(child)?;
        }
        if !matches!(name, "hr" | "br" | "img") {
            self.tag(TagKind::EndTag, name, vec![], position);
        }
        self.is_header &= name != "tr";
        Ok(())
    }

    /// Keeps a node, and gives the attribute that leads to it.
    fn source(&self, node: Node) -> Attribute {
        let mut sources = self.sources.borrow_mut();
        sources.push(node);
        attribute(SOURCE, &(sources.len() - 1).to_string())
    }

    /// Passes on where a page starts, as the element that is most like it. From within a table, the parser would move it to
    /// before that.
    fn mark(&self, node: Node, position: Position) {
        if self.tables.get() > 0 {
            let warning = pages::misplaced(node.data.as_ref(), At::node(&node));
            self.push_warning(warning);
            return;
        }
        let source = self.source(node);
        self.tag(TagKind::StartTag, "hr", vec![source], position);
    }

    /// The element that GitHub makes of a node. What the parser need not look into is an image if it belongs in a line,
    /// or else preformatted.
    fn name(&mut self, kind: &Kind) -> &'static str {
        match kind {
            Kind::Paragraph { .. } => "p",
            Kind::Heading { depth, .. } => {
                ["h1", "h2", "h3", "h4", "h5", "h6"][usize::from(depth.clamp(&1, &6) - 1)]
            }
            Kind::ThematicBreak => "hr",
            Kind::Blockquote { .. } => "blockquote",
            Kind::List { ordered: true, .. } => "ol",
            Kind::List { .. } => "ul",
            Kind::ListItem { .. } => "li",
            Kind::Emphasis { .. } => "em",
            Kind::Strong { .. } => "strong",
            Kind::Delete { .. } => "del",
            Kind::Link { children, .. } if children.is_empty() => "img", // as it is, unlike one in HTML
            Kind::Link { .. } => "a",
            Kind::Break => "br",
            Kind::Table { .. } => {
                self.is_header = true;
                "table"
            }
            Kind::TableRow { .. } => "tr",
            Kind::TableCell { .. } if self.is_header => "th",
            Kind::TableCell { .. } => "td",
            Kind::Code { .. } | Kind::Math { .. } => "pre",
            _ => "img",
        }
    }

    fn tag(&self, kind: TagKind, name: &str, attrs: Vec<Attribute>, position: Position) {
        self.send(Token::TagToken(new_tag(kind, name, attrs)), position);
    }

    fn named_tag(&self, tag: Tag, names: Vec<String>, position: Position) {
        let tree = &self.builder.sink;
        let before = tree.count();
        let name = tag.name.clone();
        self.send(Token::TagToken(tag), position);
        // The parser leaves out some, such as a cell outside a table.
        if tree.count() > before {
            tree.name_last(&name, names);
        }
    }

    fn send(&self, token: Token, position: Position) {
        if self.hidden.borrow().is_some() {
            return;
        }
        self.builder.sink.here.set(position);
        // It only ever asks for more, as what it would hide does not get here.
        let _ = self.builder.process_token(token, 1);
    }

    fn check_depth(&self, at: Point) -> Result<(), Error> {
        if self.builder.sink.is_too_deep() {
            return Err(too_deep(at));
        }
        Ok(())
    }

    fn warn(&self, at: Point, message: String) {
        let warning = Warning {
            at: At::line(at.line),
            message,
        };
        self.push_warning(warning);
    }

    fn push_warning(&self, warning: Warning) {
        let mut warnings = self.warnings.borrow_mut();
        if warnings.last() != Some(&warning) {
            warnings.push(warning);
        }
    }

    /// Each piece is read alone, so that a tag that does not end cannot take what is after it.
    fn html(&self, html: &str, position: Position) -> Result<(), Error> {
        let piece = Piece {
            feeder: self,
            position: Cell::new(position),
            has_token: Cell::new(false),
            first: Cell::new(""),
            is_alone: Cell::new(false),
            is_over: Cell::new(false),
        };
        let reader = Tokenizer::new(piece, TokenizerOpts::default());
        let piece = &reader.sink;
        let input = BufferQueue::default();
        let (mut start, mut end) = (position.start, position.start);
        let mut done = 0;
        for chunk in chunks(html) {
            let end_before = end;
            end = after(chunk, end, position.start.column);
            if !self.is_in_line {
                piece.position.set(Position { start, end });
            }
            if start == end_before {
                piece.first.set(chunk);
                let after = &html[done + chunk.len()..];
                piece.is_alone.set(is_alone(&html[..done], after));
            }
            done += chunk.len();
            input.push_back(chunk.into());
            let _ = reader.feed(&input);
            self.check_depth(start)?;
            if piece.has_token.take() {
                start = end;
            }
        }
        // It may still hold text, such as `&T`, which could be the start of `&Tab;`.
        piece.is_over.set(true);
        reader.end();
        if start != end && !piece.has_token.get() && self.hidden.borrow().is_none() {
            self.warn(start, "HTML that does not end is left out".into());
        }
        Ok(())
    }

    /// The parser also takes PHP, CDATA and others for comments, but those who wrote them did not.
    fn comment(&self, piece: &Piece<'_, '_>, words: &str, position: Position) {
        let source = piece.first.get();
        let is_hidden = self.hidden.borrow().is_some();
        if is_hidden {
            return;
        }
        if source.starts_with("<!--") {
            let Some(data) = pages::of_words(words) else {
                return;
            };
            if piece.is_alone.get() && !self.is_in_line {
                self.mark(pages::mark(data, position), position);
            } else {
                let at = At::line(position.start.line);
                let warning = pages::misplaced(Some(&data), at);
                self.warn(position.start, warning.message);
            }
            return;
        }
        if words.trim_ascii().is_empty() {
            return;
        }
        let name = source.split_ascii_whitespace().next().unwrap_or_default();
        let name = shown(name.trim_end_matches('>'));
        let message = format!("HTML is left out, with what is in it: {name}>");
        self.warn(position.start, message);
    }

    /// Keeps the place of an element that is itself left out.
    fn place(&self, tag: &Tag, position: Position) {
        let names = names(tag);
        if !names.is_empty() {
            self.named_tag(new_tag(TagKind::StartTag, "span", vec![]), names, position);
            self.tag(TagKind::EndTag, "span", vec![], position);
        }
    }

    /// Passes on a tag of the document's own, if there is a use for it.
    fn own_tag(&self, mut tag: Tag, position: Position) -> TokenSinkResult<usize> {
        let is_start = tag.kind == TagKind::StartTag;
        let is_hidden = self.hidden.borrow().is_some();
        if is_hidden {
            if !is_start && self.hidden.borrow().as_ref() == Some(&tag.name) {
                self.hidden.take();
            }
            return TokenSinkResult::Continue;
        }
        if &*tag.name == "table" {
            let open = self.tables.get();
            self.tables.set(if is_start {
                open + 1
            } else {
                open.saturating_sub(1)
            });
        }
        let role = role(&tag.name);
        if is_start && role != Role::Known {
            let name = shown(&tag.name);
            let message = match role {
                Role::Hidden(_) => format!("HTML is left out, with what is in it: <{name}>"),
                _ => format!("HTML is left out: <{name}>"),
            };
            self.warn(position.start, message);
        }
        match role {
            Role::Hidden(kind) if is_start => {
                *self.hidden.borrow_mut() = Some(tag.name);
                return TokenSinkResult::RawData(kind);
            }
            Role::Other if is_start => self.place(&tag, position),
            Role::Hidden(_) | Role::Other => {}
            Role::Known | Role::Block => {
                let names = if is_start { names(&tag) } else { vec![] };
                let known = attributes(&tag.name);
                tag.attrs
                    .retain(|attribute| known.contains(&&*attribute.name.local));
                self.named_tag(tag, names, position);
            }
        }
        TokenSinkResult::Continue
    }
}

/// The rest of a long one is the document's content.
fn shown(name: &str) -> String {
    name.chars().take(30).collect()
}

fn new_tag(kind: TagKind, name: &str, attrs: Vec<Attribute>) -> Tag {
    Tag {
        kind,
        name: LocalName::from(name),
        self_closing: false,
        attrs,
        had_duplicate_attributes: false,
    }
}

fn attribute(name: &str, value: &str) -> Attribute {
    Attribute {
        name: QualName::new(None, html5ever::ns!(), LocalName::from(name)),
        value: StrTendril::from(value),
    }
}

/// Splits where a token may start or end, so that each can have a position.
fn chunks(html: &str) -> impl Iterator<Item = &str> {
    html.split_inclusive(['>', '\n']).flat_map(|part| {
        let tags = part.match_indices('<').map(|(at, _)| at);
        let starts = [0].into_iter().chain(tags.filter(|at| *at > 0));
        let starts: Vec<_> = starts.chain([part.len()]).collect();
        let parts = starts.windows(2).map(|pair| &part[pair[0]..pair[1]]);
        parts.collect::<Vec<_>>()
    })
}

/// Whether what is between these is all that its line has.
fn is_alone(before: &str, after: &str) -> bool {
    let before = before.trim_end_matches([' ', '\t']);
    let after = after.trim_start_matches([' ', '\t', '\r']);
    (before.is_empty() || before.ends_with('\n')) && (after.is_empty() || after.starts_with('\n'))
}

/// Every line starts at the same `column`, that of the quote or list it is in.
fn after(chunk: &str, from: Point, column: usize) -> Point {
    if chunk.ends_with('\n') {
        return Point {
            line: from.line + 1,
            column,
        };
    }
    Point {
        column: from.column + chunk.chars().count(),
        ..from
    }
}

/// One piece of HTML.
struct Piece<'a, 'w> {
    feeder: &'a Feeder<'w>,
    position: Cell<Position>,
    /// Whether there was a token since it was last asked.
    has_token: Cell<bool>,
    /// How the token starts.
    first: Cell<&'a str>,
    /// Whether nothing else is in the line that it starts in.
    is_alone: Cell<bool>,
    /// Whether nothing comes after, so that a comment has no end.
    is_over: Cell<bool>,
}

impl TokenSink for Piece<'_, '_> {
    type Handle = usize;

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<usize> {
        let position = self.position.get();
        match token {
            Token::ParseError(_) | Token::EOFToken => return TokenSinkResult::Continue,
            Token::TagToken(tag) => {
                self.has_token.set(true);
                return self.feeder.own_tag(tag, position);
            }
            Token::CharacterTokens(_) => self.feeder.send(token, position),
            Token::CommentToken(_) if self.is_over.get() => return TokenSinkResult::Continue,
            Token::CommentToken(words) => self.feeder.comment(self, &words, position),
            Token::DoctypeToken(_) | Token::NullCharacterToken => {}
        }
        self.has_token.set(true);
        TokenSinkResult::Continue
    }
}

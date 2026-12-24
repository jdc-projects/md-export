//! The document tree that md-export and its plugins exchange: [mdast](https://github.com/syntax-tree/mdast).

use serde::{Deserialize, Serialize};

/// One node of the document, and what is inside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    #[serde(flatten)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
}

/// Where a node is in its source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub start: Point,
    pub end: Point,
}

/// Both count from 1; columns count characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Kind {
    Root {
        children: Vec<Node>,
    },
    Paragraph {
        children: Vec<Node>,
    },
    Heading {
        depth: u8,
        children: Vec<Node>,
    },
    ThematicBreak,
    Blockquote {
        children: Vec<Node>,
    },
    List {
        #[serde(default)]
        ordered: bool,
        #[serde(default)]
        start: Option<usize>,
        #[serde(default)]
        spread: bool,
        children: Vec<Node>,
    },
    ListItem {
        #[serde(default)]
        checked: Option<bool>,
        children: Vec<Node>,
    },
    Code {
        #[serde(default)]
        lang: Option<String>,
        #[serde(default)]
        meta: Option<String>,
        value: String,
    },
    Html {
        value: String,
    },
    Text {
        value: String,
    },
    Emphasis {
        children: Vec<Node>,
    },
    Strong {
        children: Vec<Node>,
    },
    Delete {
        children: Vec<Node>,
    },
    InlineCode {
        value: String,
    },
    Break,
    Link {
        url: String,
        #[serde(default)]
        title: Option<String>,
        children: Vec<Node>,
    },
    Image {
        url: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        alt: Option<String>,
    },
    FootnoteReference {
        identifier: String,
    },
    FootnoteDefinition {
        identifier: String,
        children: Vec<Node>,
    },
    Table {
        #[serde(default)]
        align: Vec<Option<Align>>,
        children: Vec<Node>,
    },
    TableRow {
        children: Vec<Node>,
    },
    TableCell {
        children: Vec<Node>,
    },
    /// Boxed content, named after the kind of box.
    ContainerDirective {
        name: String,
        #[serde(default)]
        attributes: Attributes,
        children: Vec<Node>,
    },
}

/// An image a node refers to as `asset:<name>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub format: ImageFormat,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Svg,
    Png,
    Jpeg,
}

impl Node {
    #[must_use]
    pub fn children(&self) -> &[Node] {
        match &self.kind {
            Kind::Root { children }
            | Kind::Paragraph { children }
            | Kind::Heading { children, .. }
            | Kind::Blockquote { children }
            | Kind::List { children, .. }
            | Kind::ListItem { children, .. }
            | Kind::Emphasis { children }
            | Kind::Strong { children }
            | Kind::Delete { children }
            | Kind::Link { children, .. }
            | Kind::FootnoteDefinition { children, .. }
            | Kind::Table { children, .. }
            | Kind::TableRow { children }
            | Kind::TableCell { children }
            | Kind::ContainerDirective { children, .. } => children,
            Kind::ThematicBreak
            | Kind::Code { .. }
            | Kind::Html { .. }
            | Kind::Text { .. }
            | Kind::InlineCode { .. }
            | Kind::Break
            | Kind::Image { .. }
            | Kind::FootnoteReference { .. } => &[],
        }
    }

    pub fn children_mut(&mut self) -> &mut [Node] {
        match &mut self.kind {
            Kind::Root { children }
            | Kind::Paragraph { children }
            | Kind::Heading { children, .. }
            | Kind::Blockquote { children }
            | Kind::List { children, .. }
            | Kind::ListItem { children, .. }
            | Kind::Emphasis { children }
            | Kind::Strong { children }
            | Kind::Delete { children }
            | Kind::Link { children, .. }
            | Kind::FootnoteDefinition { children, .. }
            | Kind::Table { children, .. }
            | Kind::TableRow { children }
            | Kind::TableCell { children }
            | Kind::ContainerDirective { children, .. } => children,
            Kind::ThematicBreak
            | Kind::Code { .. }
            | Kind::Html { .. }
            | Kind::Text { .. }
            | Kind::InlineCode { .. }
            | Kind::Break
            | Kind::Image { .. }
            | Kind::FootnoteReference { .. } => &mut [],
        }
    }
}

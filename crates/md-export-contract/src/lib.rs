//! The document tree that md-export and its plugins exchange: [mdast](https://github.com/syntax-tree/mdast).

mod design;
mod look;
mod manifest;
mod messages;
mod schemas;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;

pub use design::{
    BodyLook, BoxesLook, CaptionLook, CodeBorder, CodeLook, DESIGN, Design, DesignFile,
    DesignOption, Extends, HeadingAlign, HeadingLook, InGit, LeadLook, Length, Levels, Line, Logo,
    LogoPicture, Named, OtherColours, PageLook, Paint, Palette, PictureColours, QuoteLook, Running,
    RunningText, Shade, Slots, Spacing, SubtitleLook, TableHeader, TableLines, TableLook,
    TableWidth, TextAlign, Weight,
};
pub use look::{Colour, Look, Tone};
pub use manifest::{Download, FromDesign, Manifest, Part, PluginKind, Runtime, platform};
pub use messages::{
    Band, BandImage, CONTRACT, Drawn, File, FontFile, FontStyle, Form, Match, Matched, Message,
    Metadata, Need, Page, PageNumber, Piece, Problem, RenderRequest, RenderResponse, Replacement,
    Request, Response, Syntax,
};
pub use schemas::schemas;

mod packed {
    use std::fmt;

    use base64::{Engine, display::Base64Display, prelude::BASE64_STANDARD};
    use serde::{
        Deserializer, Serializer,
        de::{Error, Visitor},
    };

    pub(crate) fn serialize<S: Serializer>(data: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        // Piece by piece, as a picture can be large.
        serializer.collect_str(&Base64Display::new(data, &BASE64_STANDARD))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        deserializer.deserialize_str(Packed)
    }

    /// Reads the text where it is, without a copy.
    struct Packed;

    impl Visitor<'_> for Packed {
        type Value = Vec<u8>;

        fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
            to.write_str("base64")
        }

        fn visit_str<E: Error>(self, text: &str) -> Result<Vec<u8>, E> {
            BASE64_STANDARD.decode(text).map_err(E::custom)
        }
    }
}

/// One node of the document, and what is inside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Node {
    #[serde(flatten)]
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Data>,
}

/// What mdast has no place for. A plugin that does not know one can ignore it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is of its own, as they are in JSON"
)]
pub struct Data {
    /// The file a node is from, if not the main document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// For an image, how wide it is, instead of its own size. With only one of these, it keeps its shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<Width>,
    /// For an image, how tall it is, in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// For a table, whether its first row is like the others, and not a header.
    #[serde(default, skip_serializing_if = "is_false")]
    pub headless: bool,
    /// For a paragraph, heading or cell, where its lines are, and for a table, where that is. A cell has it if it differs
    /// from its column. Code has it for what may replace that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// For `text` and `inlineCode`, how it looks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<Style>,
    /// For the first child of a `containerDirective`, whether it is the heading of that, as in mdast's own.
    #[serde(default, skip_serializing_if = "is_false")]
    pub directive_label: bool,
    /// For a heading, the name that links lead to it by, such as `next-steps` for `#next-steps`. The core gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// For a heading, its number, such as `1.2`, for a renderer that draws `numbers`. In others, the text starts with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The places that start here, which links lead to as they do to headings. Of two with the same name, the first counts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    /// Those that start after the last line of a `code`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end_names: Vec<String>,
    /// For a `containerDirective`, its colours: without any, it is a plain box. For `text` and `inlineCode`, how it looks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    /// For a list, what is beside each item, and for a `containerDirective`, beside all of it, instead of a box. May be empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
    /// For a `containerDirective`, puts its children beside each other, in columns with these shares of the width. The next
    /// row starts after the last column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<f64>,
    /// For a `containerDirective`, whether it stays on one page if it fits there. It has no box without a look or title.
    #[serde(default, skip_serializing_if = "is_false")]
    pub group: bool,
    /// For a block that is in no other, whether it starts a page.
    #[serde(default, skip_serializing_if = "is_false")]
    pub new_page: bool,
    /// For a block that is in no other, whether it is on a page that is turned to be wider than tall. On an empty paragraph it is
    /// for all blocks after that, until another says something else. A renderer gets it on each block, and `newPage` where it starts
    /// and ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landscape: Option<bool>,
    /// For a block, the space before it, more than there is anyway, as a multiple of the size of text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<f64>,
    /// For a link to a place in the document, whether it shows the number of the page that it leads to, where there are pages,
    /// instead of its text. That may be empty.
    #[serde(default, skip_serializing_if = "is_false")]
    pub page: bool,
    /// For `text`, whether it is dots up to what follows, which is then at the end of the line, where there are pages.
    #[serde(default, skip_serializing_if = "is_false")]
    pub filler: bool,
    /// For a paragraph in a `containerDirective`, whether it is the caption of all else in that. Such a box has nothing else to
    /// draw. The core puts it first if a table is, and else last.
    #[serde(default, skip_serializing_if = "is_false")]
    pub caption: bool,
    /// For `text`, asks for a number at its end, after what it says. The core gives the next one of its kind, also across the files
    /// of a combined document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Count>,
    /// For `text` in a link to something with a `count`, such as a caption, whether it says what the text with that does, such as
    /// "Figure 2". What the link leads to is what the caption is of, or anything in that.
    #[serde(default, skip_serializing_if = "is_false")]
    pub label: bool,
    /// For `code` in a language that md-export knows, what it says, in lines of pieces that each have one look, for a renderer
    /// that draws `code`.
    #[serde(
        default,
        deserialize_with = "if_valid",
        skip_serializing_if = "Option::is_none"
    )]
    pub lines: Option<Vec<Vec<CodePiece>>>,
    /// What it is for, such as `collapsible`. Only a hint: it must be right without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

/// Some of a line of code.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CodePiece {
    pub text: String,
    /// Where its colour is in `code_colours` of the request, from 0. Without one, it has that of ordinary text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<usize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub underline: bool,
}

/// A number that the core gives.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    /// Its kind, in lowercase letters, such as `figure`: each has numbers of its own.
    pub of: String,
    /// Whether they start again in each chapter, whose number is then before them, such as `2.1`. Chapters are the largest
    /// headings, but for a title.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_chapter: bool,
}

/// Named after its element in HTML.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    /// Lower and smaller.
    Sub,
    /// Higher and smaller.
    Sup,
    /// A key, or what to type. Each node with it is one of its own.
    Kbd,
    /// Marked, as with a pen.
    Mark,
}

/// The `name` of a `containerDirective` that the core makes for something with a caption.
pub const FIGURE: &str = "figure";

/// The `role` of a `containerDirective` that a reader can open and close, where the format allows it.
pub const COLLAPSIBLE: &str = "collapsible";

/// The `role` of a list of links to headings. A format may have such lists of its own.
pub const CONTENTS: &str = "contents";

/// The `role` of the first node of a cover. The first after it has `newPage`.
pub const COVER: &str = "cover";

/// The `role` of the first node of a title with something above it, which may be a box around both. If the first node has this
/// role or `cover`, the title of a combined document is there already.
pub const TITLE: &str = "title";

/// The `role` of the paragraph that is the subtitle, right after the title. Its text has its look already, and `subtitle` in the
/// design says how far it is from what is around it.
pub const SUBTITLE: &str = "subtitle";

/// Leaves out what a plugin may have had there before the contract did.
fn if_valid<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(from)?).ok())
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "what serde asks for")]
fn is_false(value: &bool) -> bool {
    !value
}

/// In pixels, or as a part of the space there is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Width {
    Pixels(f64),
    Percent { percent: f64 },
}

/// Where a node is in its source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Position {
    pub start: Point,
    pub end: Point,
}

/// Both count from 1; columns count characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Point {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Attributes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// For one that a reader can open and close, whether it is open at first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Kind {
    Root {
        children: Vec<Node>,
    },
    Paragraph {
        children: Vec<Node>,
    },
    Heading {
        #[schemars(range(min = 1, max = 6))]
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
    /// Only while parsing.
    #[schemars(skip)]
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
    /// Only for transforms, as is `inlineMath`: the core turns any left into code.
    Math {
        value: String,
    },
    InlineMath {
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Asset {
    #[serde(rename = "type")]
    pub format: ImageFormat,
    /// In base64.
    #[serde(with = "packed")]
    #[schemars(with = "String", extend("contentEncoding" = "base64"))]
    pub data: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline: Option<Inline>,
}

/// The size of an image that belongs in a line of text, in ems of that text.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Inline {
    pub height: f64,
    /// How much of the height is below the baseline.
    pub depth: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ImageFormat {
    #[serde(rename = "image/svg+xml")]
    Svg,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
    /// Only for a renderer that has it in `images`, as is WebP.
    #[serde(rename = "image/gif")]
    Gif,
    #[serde(rename = "image/webp")]
    WebP,
}

macro_rules! children {
    ($kind:expr, $children:ident, $some:expr, $none:expr) => {
        match $kind {
            Kind::Root { $children }
            | Kind::Paragraph { $children }
            | Kind::Heading { $children, .. }
            | Kind::Blockquote { $children }
            | Kind::List { $children, .. }
            | Kind::ListItem { $children, .. }
            | Kind::Emphasis { $children }
            | Kind::Strong { $children }
            | Kind::Delete { $children }
            | Kind::Link { $children, .. }
            | Kind::FootnoteDefinition { $children, .. }
            | Kind::Table { $children, .. }
            | Kind::TableRow { $children }
            | Kind::TableCell { $children }
            | Kind::ContainerDirective { $children, .. } => $some,
            Kind::ThematicBreak
            | Kind::Code { .. }
            | Kind::Html { .. }
            | Kind::Text { .. }
            | Kind::InlineCode { .. }
            | Kind::Math { .. }
            | Kind::InlineMath { .. }
            | Kind::Break
            | Kind::Image { .. }
            | Kind::FootnoteReference { .. } => $none,
        }
    };
}

impl Node {
    /// Where its lines are, if it says so.
    #[must_use]
    pub fn align(&self) -> Option<Align> {
        self.data.as_ref()?.align
    }

    /// The name of a heading, for links.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.data.as_ref()?.id.as_deref()
    }

    /// What is beside it, or beside each of its items, if it says so.
    #[must_use]
    pub fn marker(&self) -> Option<&str> {
        self.data.as_ref()?.marker.as_deref()
    }

    #[must_use]
    pub fn look(&self) -> Option<&Look> {
        self.data.as_ref()?.look.as_ref()
    }

    /// Whether it stays on one page.
    #[must_use]
    pub fn is_group(&self) -> bool {
        self.data.as_ref().is_some_and(|data| data.group)
    }

    /// Whether it starts a page.
    #[must_use]
    pub fn is_on_new_page(&self) -> bool {
        self.data.as_ref().is_some_and(|data| data.new_page)
    }

    /// Whether it is on a page that is turned to be wider than tall.
    #[must_use]
    pub fn is_landscape(&self) -> bool {
        let data = self.data.as_ref();
        data.and_then(|data| data.landscape).unwrap_or_default()
    }

    /// More than there is anyway, before it.
    #[must_use]
    pub fn space(&self) -> Option<f64> {
        self.data.as_ref()?.space
    }

    /// Whether its children are beside each other.
    #[must_use]
    pub fn has_columns(&self) -> bool {
        matches!(self.kind, Kind::ContainerDirective { .. }) && !self.columns().is_empty()
    }

    /// The share of the width that each has.
    #[must_use]
    pub fn columns(&self) -> &[f64] {
        self.data.as_ref().map_or(&[], |data| &data.columns)
    }

    #[must_use]
    pub fn role(&self) -> Option<&str> {
        self.data.as_ref()?.role.as_deref()
    }

    /// Whether it is the caption of what is beside it.
    #[must_use]
    pub fn is_caption(&self) -> bool {
        self.data.as_ref().is_some_and(|data| data.caption)
    }

    #[must_use]
    pub fn is_label(&self) -> bool {
        self.data.as_ref().is_some_and(|data| data.directive_label)
    }

    /// Those of the places that start here.
    #[must_use]
    pub fn names(&self) -> &[String] {
        self.data.as_ref().map_or(&[], |data| &data.names)
    }

    /// Those of the places after its last line, if it is code.
    #[must_use]
    pub fn end_names(&self) -> &[String] {
        self.data.as_ref().map_or(&[], |data| &data.end_names)
    }

    /// The file it is from, if not the main document.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.data.as_ref()?.file.as_deref()
    }

    /// The data of one that is made from it, and so is from the same file.
    #[must_use]
    pub fn source(&self) -> Option<Data> {
        self.file().map(|file| Data {
            file: Some(file.into()),
            ..Data::default()
        })
    }

    #[must_use]
    pub fn children(&self) -> &[Node] {
        children!(&self.kind, children, children, &[])
    }

    /// `None` for a node that cannot have any.
    pub fn children_mut(&mut self) -> Option<&mut Vec<Node>> {
        children!(&mut self.kind, children, Some(children), None)
    }
}

impl Kind {
    /// The `type` of every node that a document can hold, which `html` is not once parsed.
    pub(crate) const NAMES: [&str; 24] = [
        "root",
        "paragraph",
        "heading",
        "thematicBreak",
        "blockquote",
        "list",
        "listItem",
        "code",
        "text",
        "emphasis",
        "strong",
        "delete",
        "inlineCode",
        "math",
        "inlineMath",
        "break",
        "link",
        "image",
        "footnoteReference",
        "footnoteDefinition",
        "table",
        "tableRow",
        "tableCell",
        "containerDirective",
    ];

    /// The `type` in JSON.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Root { .. } => "root",
            Self::Paragraph { .. } => "paragraph",
            Self::Heading { .. } => "heading",
            Self::ThematicBreak => "thematicBreak",
            Self::Blockquote { .. } => "blockquote",
            Self::List { .. } => "list",
            Self::ListItem { .. } => "listItem",
            Self::Code { .. } => "code",
            Self::Html { .. } => "html",
            Self::Text { .. } => "text",
            Self::Emphasis { .. } => "emphasis",
            Self::Strong { .. } => "strong",
            Self::Delete { .. } => "delete",
            Self::InlineCode { .. } => "inlineCode",
            Self::Math { .. } => "math",
            Self::InlineMath { .. } => "inlineMath",
            Self::Break => "break",
            Self::Link { .. } => "link",
            Self::Image { .. } => "image",
            Self::FootnoteReference { .. } => "footnoteReference",
            Self::FootnoteDefinition { .. } => "footnoteDefinition",
            Self::Table { .. } => "table",
            Self::TableRow { .. } => "tableRow",
            Self::TableCell { .. } => "tableCell",
            Self::ContainerDirective { .. } => "containerDirective",
        }
    }
}

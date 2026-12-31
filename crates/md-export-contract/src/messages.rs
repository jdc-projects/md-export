use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Asset, Colour, Design, Kind, Line, Node, Weight};

/// The version of the contract, which both sides give.
pub const CONTRACT: u32 = 1;

/// Which nodes a transform wants.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// The node's `type`.
    #[schemars(extend("enum" = Kind::NAMES))]
    #[serde(rename = "type")]
    pub kind: String,
    /// For code blocks, the language, in any case.
    pub lang: Option<String>,
}

impl Match {
    /// # Errors
    /// If no node can match.
    pub fn check(&self) -> Result<(), String> {
        if !Kind::NAMES.contains(&self.kind.as_str()) {
            return Err(format!("cannot match type {:?}", self.kind));
        }
        if self.lang.is_some() && self.kind != "code" {
            return Err(format!("{:?} has no `lang` to match", self.kind));
        }
        Ok(())
    }

    #[must_use]
    pub fn accepts(&self, kind: &Kind) -> bool {
        if self.kind != kind.name() {
            return false;
        }
        let Some(wanted) = &self.lang else {
            return true;
        };
        matches!(kind, Kind::Code { lang: Some(lang), .. } if lang.eq_ignore_ascii_case(wanted))
    }
}

/// Syntax that is ordinary text unless a transform asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Syntax {
    /// `$...$` and `$$...$$`.
    Math,
}

/// What a plugin reads from stdin.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Message<'a, T> {
    #[schemars(extend("const" = CONTRACT))]
    pub contract: u32,
    pub kind: &'a str,
    #[serde(flatten)]
    pub request: T,
}

/// What a transform is given.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Request {
    /// The document's creation date, in RFC 3339 and UTC.
    pub date: String,
    /// The plugin's defaults, with the user's options over them.
    pub options: Value,
    pub nodes: Vec<Matched>,
    /// Those it has asked for so far, by the path it gave.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, File>,
    /// How the document is to look, unless the config leaves that to each format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<Design>,
}

/// A file a transform asked for, in the forms it asked for, or why it cannot have it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub struct File {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mdast: Option<Node>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Matched {
    pub id: String,
    pub node: Node,
}

/// What a transform answers: only `needs`, or each ID exactly once in `replacements` or `errors`, unless an option is
/// wrong.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
pub struct Response {
    #[schemars(extend("const" = CONTRACT))]
    pub contract: u32,
    /// Files to have before it can answer.
    #[serde(default)]
    pub needs: Vec<Need>,
    #[serde(default)]
    pub replacements: Vec<Replacement>,
    /// New images, by the name that nodes use. Only SVG and PNG.
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
    #[serde(default)]
    pub errors: Vec<Problem>,
    #[serde(default)]
    pub warnings: Vec<Problem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
pub struct Need {
    /// Relative to the main document.
    pub path: String,
    #[serde(rename = "as")]
    pub form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Form {
    Text,
    /// Parsed as the main document is, and safe to put in it.
    Mdast,
}

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
pub struct Replacement {
    pub id: String,
    pub nodes: Vec<Node>,
}

/// An error or a warning. A transform's error needs an ID or an option.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Problem {
    /// The node it is about.
    pub id: Option<String>,
    /// The option with a bad value, dotted if it is inside a table. Stops the conversion.
    pub option: Option<String>,
    pub message: String,
    /// In `file`; by default the node's first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// By default the node's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// What a renderer is given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RenderRequest {
    /// The document's creation date, in RFC 3339 and UTC.
    pub date: String,
    pub format: String,
    /// The plugin's defaults, with the user's options over them.
    pub options: Value,
    pub document: Node,
    /// If the document is several combined, where each starts among the children of its root. Each belongs on a page of
    /// its own, after a list of contents that links to their headings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<usize>,
    pub metadata: Metadata,
    pub assets: BTreeMap<String, Asset>,
    /// Each file of the fonts that the config names in `fonts`, for options that name one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontFile>,
    /// How the document is to look, unless the config leaves that to each format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design: Option<Design>,
    /// What is at the top of each page, or once at the start if there are no pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<Band>,
    /// What is at the bottom of each page, or once at the end. If there is one, there are no other page numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<Band>,
    /// The colours that the `lines` of code are in, for a renderer that draws `code`, if there are any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub code_colours: Vec<Colour>,
}

/// A header or footer. It is not on a first page whose first node has the role `cover`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Band {
    /// Where lines start, also if that is on the right.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub middle: Vec<Piece>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub right: Vec<Piece>,
    /// As a multiple of the size of text.
    pub size: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// Between it and the text of the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Line<Colour, f64>>,
    /// At the edge of the paper, all the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<Line<Colour, f64>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Piece {
    Text { text: String },
    Page { page: PageNumber },
    Image { image: BandImage },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PageNumber {
    /// That of this page.
    Number,
    /// How many there are.
    Count,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BandImage {
    /// That of an asset, as an `image` has it.
    pub url: String,
    pub alt: String,
    /// In points.
    pub height: f64,
}

/// One style of a font. A family may lack some, and then has those closest to them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FontFile {
    /// As the config has it. The file itself may use another name.
    pub family: String,
    /// From 1 to 1000, where 400 is regular and 700 bold.
    pub weight: u16,
    pub style: FontStyle,
    /// Its SPDX identifier, such as `OFL-1.1`, if it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    /// Of a TrueType or OpenType file. Left out only when options are checked before the font is installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub enum FontStyle {
    Normal,
    Italic,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Metadata {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub lang: Option<String>,
}

/// What a renderer drew.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drawn {
    File(Vec<u8>),
    /// A file for each page.
    Pages(Vec<Vec<u8>>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Page(
    #[serde(with = "crate::packed")]
    #[schemars(with = "String", extend("contentEncoding" = "base64"))]
    pub Vec<u8>,
);

/// What a renderer answers: the file, its pages, or errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RenderResponse {
    #[schemars(extend("const" = CONTRACT))]
    pub contract: u32,
    /// The file, in base64.
    #[serde(default, with = "crate::packed")]
    #[schemars(with = "String", extend("contentEncoding" = "base64"))]
    pub output: Vec<u8>,
    /// Instead of `output`, a file in base64 for each page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub errors: Vec<Problem>,
    #[serde(default)]
    pub warnings: Vec<Problem>,
}

impl RenderResponse {
    /// # Errors
    /// If it holds no file, an empty one, or both kinds.
    pub fn drawn(self) -> Result<Drawn, String> {
        let pages: Vec<_> = self.pages.into_iter().map(|page| page.0).collect();
        match (self.output.is_empty(), pages.is_empty()) {
            (true, true) => Err("gave neither output nor errors".into()),
            (false, false) => Err("gave both `output` and `pages`".into()),
            (false, true) => Ok(Drawn::File(self.output)),
            (true, false) if pages.iter().any(Vec::is_empty) => Err("gave an empty page".into()),
            (true, false) => Ok(Drawn::Pages(pages)),
        }
    }
}

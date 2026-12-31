//! How a document looks, in every format alike.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Colour, Tone, is_false};

/// The version of `design.yaml`.
pub const DESIGN: u32 = 1;

/// What is in a `design.yaml`. A setting that is left out is that of the design it extends, or up to each format.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DesignFile {
    #[schemars(extend("const" = DESIGN))]
    pub version: u32,
    /// The design it starts from: the name of one of md-export's, a folder relative to this one, or one in a Git repository. By
    /// default `plain`.
    pub extends: Option<Extends>,
    /// The fonts from Google Fonts that it needs, besides those of the design it extends.
    pub fonts: Option<Vec<String>>,
    /// Those that its users may change. By default those of the design it extends.
    pub options: Option<Vec<DesignOption>>,
    /// For the title, headings and headers of tables.
    pub primary: Option<Shade>,
    /// For notes and quotes. By default `primary`, if this design sets that.
    pub secondary: Option<Shade>,
    /// For links. By default `secondary`, or else `primary`, if this design sets that.
    pub accent: Option<Shade>,
    pub text: Option<Shade>,
    /// For charts with several series.
    pub charts: Option<Vec<Shade>>,
    pub heading_font: Option<String>,
    pub body_font: Option<String>,
    pub code_font: Option<String>,
    /// Of boxes and blocks of code.
    pub corners: Option<Corners>,
    /// Where lines of text end.
    pub align: Option<Alignment>,
    /// How much space there is between lines, paragraphs and headings. By default `normal`, which is the design's own.
    pub spacing: Option<Spacing>,
    pub table_style: Option<TableStyle>,
    /// Whether headings have numbers, such as `1.2`.
    pub numbered_headings: Option<bool>,
    pub logo: Option<Logo>,
    /// At the top of each page.
    pub header: Option<Running>,
    /// At the bottom of each page.
    pub footer: Option<Running>,
    /// Whether there is a page before all others, with the title, the authors, the date and the logo.
    pub cover: Option<bool>,
    /// What is above the title, on the same block of colour if that has one.
    pub above_title: Option<Slots>,
    /// The other colours.
    pub colours: Option<OtherColours>,
    pub page: Option<PageLook<Length>>,
    pub body: Option<BodyLook<Shade, Length>>,
    pub headings: Option<Levels<Shade, Length>>,
    pub subtitle: Option<SubtitleLook<Shade>>,
    pub tables: Option<TableLook<Shade, Length>>,
    pub boxes: Option<BoxesLook<Shade, Length>>,
    pub quotes: Option<QuoteLook<Shade, Length>>,
    pub code: Option<CodeLook<Shade, Length>>,
    pub captions: Option<CaptionLook<Shade>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Extends {
    Named(String),
    Git(InGit),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InGit {
    /// The address of the repository, which starts with `https://`.
    pub git: String,
    /// A tag, branch or commit.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The folder of the design in the repository, if not its root.
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DesignOption {
    Primary,
    Secondary,
    Accent,
    Text,
    Charts,
    HeadingFont,
    BodyFont,
    CodeFont,
    Corners,
    Align,
    Spacing,
    TableStyle,
    NumberedHeadings,
    Logo,
    Header,
    Footer,
    Cover,
}

impl DesignOption {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Accent => "accent",
            Self::Text => "text",
            Self::Charts => "charts",
            Self::HeadingFont => "heading_font",
            Self::BodyFont => "body_font",
            Self::CodeFont => "code_font",
            Self::Corners => "corners",
            Self::Align => "align",
            Self::Spacing => "spacing",
            Self::TableStyle => "table_style",
            Self::NumberedHeadings => "numbered_headings",
            Self::Logo => "logo",
            Self::Header => "header",
            Self::Footer => "footer",
            Self::Cover => "cover",
        }
    }
}

/// A picture: an SVG, PNG, JPEG, GIF or WebP in the folder of the design, or in that of the config that sets it.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged, try_from = "Value")]
#[schemars(!try_from)]
pub enum Logo {
    /// `false` for none.
    Shown(bool),
    File(String),
    Picture(LogoPicture),
}

#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LogoPicture {
    pub file: Option<String>,
    /// What it says to those who cannot see it.
    pub alt: Option<String>,
    /// In a header or footer. On a cover it is twice as tall.
    pub height: Option<Length>,
}

impl TryFrom<Value> for Logo {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        match value {
            Value::Bool(shown) => Ok(Self::Shown(shown)),
            Value::String(file) if !file.is_empty() => Ok(Self::File(file)),
            Value::Object(_) => serde_json::from_value(value)
                .map(Self::Picture)
                .map_err(|error| error.to_string()),
            _ => Err("must be a file, a table with `file`, or false".into()),
        }
    }
}

/// What is at the top or bottom of each page.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged, try_from = "Value")]
#[schemars(!try_from)]
pub enum Running {
    /// `false` for none.
    Shown(bool),
    Text(Box<RunningText>),
}

impl TryFrom<Value> for Running {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        match value {
            Value::Bool(shown) => Ok(Self::Shown(shown)),
            Value::Object(_) => serde_json::from_value(value)
                .map(Self::Text)
                .map_err(|error| error.to_string()),
            _ => Err("must be a table with `left`, `middle` and `right`, or false".into()),
        }
    }
}

/// Text where `{title}`, `{subtitle}`, `{authors}`, `{date}`, `{page}`, `{pages}` and `{logo}` stand for what they name. The
/// left is where lines start, also if that is on the right.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Slots {
    pub left: Option<String>,
    pub middle: Option<String>,
    pub right: Option<String>,
}

/// `Slots`, and how they look.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunningText {
    pub left: Option<String>,
    pub middle: Option<String>,
    pub right: Option<String>,
    /// As a multiple of the size of text.
    pub size: Option<f64>,
    pub weight: Option<Weight>,
    pub colour: Option<Shade>,
    /// Between it and the text of the page.
    pub line: Option<Line<Shade, Length>>,
    /// At the edge of the paper, all the way.
    pub bar: Option<Line<Shade, Length>>,
}

/// How corners look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Corners {
    Square,
    Round,
}

/// Where lines of text end, as an option.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    /// Wherever the last word does. In text that runs from right to left, they start on the right.
    Left,
    /// At the same place, but for the last of a paragraph.
    Justified,
}

/// How much space there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Spacing {
    Tight,
    Normal,
    Roomy,
}

/// Which lines and backgrounds tables have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableStyle {
    /// Only a line below the header.
    Minimal,
    /// One below each row.
    Lines,
    /// A background for every other row.
    Striped,
    /// Lines around every cell.
    Grid,
}

/// The names of a design's colours.
const NAMED: [&str; 8] = [
    "primary",
    "secondary",
    "accent",
    "text",
    "quiet",
    "line",
    "soft",
    "page",
];
/// Those that have a tint, with `-light`, and a shade, with `-dark`.
const MAIN: [&str; 3] = ["primary", "secondary", "accent"];

/// A colour in a `design.yaml`: `#rrggbb`, the name of one of the design's, or one for each of `light` and `dark`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged, try_from = "Value")]
#[schemars(!try_from)]
pub enum Shade {
    One(Named),
    Two { light: Named, dark: Named },
}

/// `#rrggbb`, or the name of one of the design's colours, some of which also have a tint and a shade.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
pub struct Named(
    #[schemars(regex(
        pattern = "^(#[0-9a-fA-F]{6}|(primary|secondary|accent)(-light|-dark)?|text|quiet|line|soft|page)$"
    ))]
    pub String,
);

impl TryFrom<Value> for Shade {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        let named = |value: &Value| {
            let text = value.as_str().filter(|text| {
                let main = text
                    .strip_suffix("-light")
                    .or_else(|| text.strip_suffix("-dark"));
                Tone::try_from((*text).to_owned()).is_ok_and(|tone| !tone.is_name())
                    || NAMED.contains(text)
                    || main.is_some_and(|main| MAIN.contains(&main))
            });
            text.map(|text| Named(text.into())).ok_or_else(|| {
                let names = NAMED.join(", ");
                format!("{value} is not a colour: it must be like \"#0969da\", one of {names}, or one of the first three with -light or -dark")
            })
        };
        let Value::Object(both) = &value else {
            return named(&value).map(Self::One);
        };
        match (both.get("light"), both.get("dark")) {
            (Some(light), Some(dark)) if both.len() == 2 => Ok(Self::Two {
                light: named(light)?,
                dark: named(dark)?,
            }),
            _ => Err("a colour in two parts needs `light` and `dark`, and nothing else".into()),
        }
    }
}

/// Such as `20mm`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[serde(try_from = "String")]
#[schemars(!try_from)]
pub struct Length(#[schemars(with = "String")] pub f64);

impl TryFrom<String> for Length {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let units = [
            ("mm", 72.0 / 25.4),
            ("cm", 72.0 / 2.54),
            ("in", 72.0),
            ("pt", 1.0),
        ];
        let read = |(unit, points): (&str, f64)| {
            let number: f64 = text.strip_suffix(unit)?.trim_end().parse().ok()?;
            let length = number * points;
            (length.is_finite() && length >= 0.0).then_some(Self(length))
        };
        units.into_iter().find_map(read).ok_or_else(|| {
            format!("{text:?} is not a length in mm, cm, in or pt, such as \"20mm\"")
        })
    }
}

/// The other colours of a `design.yaml`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OtherColours {
    /// Of text that matters less.
    pub quiet: Option<Shade>,
    /// Between rows, and beside quotes.
    pub line: Option<Shade>,
    /// A background, such as that of code.
    pub soft: Option<Shade>,
}

/// For formats with pages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageLook<L> {
    /// Such as `a4`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper: Option<String>,
    /// On each side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<L>,
}

/// One of no width is none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Line<C, L> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<L>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
}

/// The text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyLook<C, L> {
    /// In points, as all lengths that a plugin gets are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<L>,
    /// From one line to the next, as a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f64>,
    /// Between paragraphs, besides that between lines, as a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    /// How much further in than headings of levels 1 and 2 all else starts, as a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead: Option<LeadLook<C>>,
}

/// A paragraph right after a heading of level 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeadLook<C> {
    /// As a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
}

/// Its sizes are multiples of the size of text, but for `letter_spacing`, which is one of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeadingLook<C, L> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<HeadingAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<f64>,
    /// The space before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<f64>,
    /// The space after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<f64>,
    /// A block of colour, as wide as the page allows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_above: Option<Line<C, L>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_below: Option<Line<C, L>>,
}

/// By level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Levels<C, L> {
    #[serde(rename = "1", skip_serializing_if = "Option::is_none")]
    pub h1: Option<HeadingLook<C, L>>,
    #[serde(rename = "2", skip_serializing_if = "Option::is_none")]
    pub h2: Option<HeadingLook<C, L>>,
    #[serde(rename = "3", skip_serializing_if = "Option::is_none")]
    pub h3: Option<HeadingLook<C, L>>,
    #[serde(rename = "4", skip_serializing_if = "Option::is_none")]
    pub h4: Option<HeadingLook<C, L>>,
    #[serde(rename = "5", skip_serializing_if = "Option::is_none")]
    pub h5: Option<HeadingLook<C, L>>,
    #[serde(rename = "6", skip_serializing_if = "Option::is_none")]
    pub h6: Option<HeadingLook<C, L>>,
}

impl<C, L> Default for BodyLook<C, L> {
    fn default() -> Self {
        Self {
            size: None,
            line_height: None,
            space: None,
            align: None,
            indent: None,
            lead: None,
        }
    }
}

impl<C, L> Default for HeadingLook<C, L> {
    fn default() -> Self {
        Self {
            size: None,
            weight: None,
            italic: None,
            colour: None,
            align: None,
            letter_spacing: None,
            above: None,
            below: None,
            fill: None,
            line_above: None,
            line_below: None,
        }
    }
}

impl<C, L> Default for Levels<C, L> {
    fn default() -> Self {
        Self {
            h1: None,
            h2: None,
            h3: None,
            h4: None,
            h5: None,
            h6: None,
        }
    }
}

impl<C, L> Levels<C, L> {
    /// From the first.
    pub fn each_mut(&mut self) -> [&mut Option<HeadingLook<C, L>>; 6] {
        let Self {
            h1,
            h2,
            h3,
            h4,
            h5,
            h6,
        } = self;
        [h1, h2, h3, h4, h5, h6]
    }
}

/// The line below the title that `subtitle` in a document gives. Its sizes are multiples of the size of text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubtitleLook<C> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    /// On the block of colour of a title, it has the colour of the text there instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    /// The space between the title and it, instead of that below the title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<f64>,
    /// The space after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<f64>,
}

impl<C> Default for SubtitleLook<C> {
    fn default() -> Self {
        Self {
            size: None,
            weight: None,
            italic: None,
            colour: None,
            above: None,
            below: None,
        }
    }
}

/// Tables.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableLook<C, L> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<TableWidth>,
    /// Where one that is not as wide as the page is, unless the document says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<HeadingAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<TableLines>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line<C, L>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<TableHeader<C, L>>,
    /// The background of every other row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stripes: Option<C>,
}

/// The first row of a table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TableHeader<C, L> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
    /// Below it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line<C, L>>,
}

/// Notes and other boxes. Each has a colour of its own, from the transform that made it, or else `colour`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoxesLook<C, L> {
    /// For notes, and boxes without a colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
    /// The width of the bar at its side, in its colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<L>,
    /// Around it, by default in its colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Line<C, L>>,
    /// Whether its background is a tint of its colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<bool>,
    /// Whether its title is on a block of its colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_fill: Option<bool>,
    /// Of its corners, where the format has round ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<L>,
}

/// Quotes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuoteLook<C, L> {
    /// As a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// As a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    /// At its side.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar: Option<Line<C, L>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
}

/// Blocks of code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CodeLook<C, L> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<CodeBorder>,
    /// That of the border.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Line<C, L>>,
    /// Of its corners, where the format has round ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<L>,
}

/// Captions of pictures, code and tables.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaptionLook<C> {
    /// As a multiple of the size of text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<C>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    /// Where they are, with the pictures that have one, unless the document says. That of a table is where the table is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<HeadingAlign>,
}

/// How heavy letters are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Regular,
    Bold,
}

/// Where lines of text end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    /// Wherever the last word does.
    Start,
    /// At the same place, but for the last of a paragraph.
    Justify,
}

/// Where something is on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeadingAlign {
    /// Where lines start.
    Start,
    Center,
}

/// How wide a table is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableWidth {
    /// As what is in it needs.
    Auto,
    /// As the page allows.
    Full,
}

/// Which lines a table has, besides that below its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TableLines {
    /// Around every cell.
    All,
    /// Below every row.
    Rows,
    /// Above and below the table.
    Ends,
    None,
}

/// Which lines a block of code has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodeBorder {
    /// Around it.
    All,
    /// Above and below it.
    Ends,
    None,
}

/// A design as plugins get it. What is left out is up to the plugin. Each colour can be used as it is: text is readable where
/// the design has it. Lengths are in points.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Design {
    #[serde(default, skip_serializing_if = "is_empty")]
    pub colours: Palette,
    /// For what plugins draw, if the design has colours of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<PictureColours>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading_font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageLook<f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<BodyLook<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headings: Option<Levels<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<TableLook<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxes: Option<BoxesLook<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quotes: Option<QuoteLook<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeLook<Colour, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions: Option<CaptionLook<Colour>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<SubtitleLook<Colour>>,
    /// Whether headings have numbers. The core puts them there, so this is only to know.
    #[serde(default, skip_serializing_if = "is_false")]
    pub numbered_headings: bool,
    /// What to multiply all spaces in the text by: those above and below headings, those between paragraphs, and what the
    /// height of a line is above 1. It also applies to those that the design leaves to the format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
}

/// The colours for diagrams, charts and other pictures. They are for a light page, which all pictures have behind them. Each is
/// a `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PictureColours {
    /// For things that differ, which people can tell apart, the most important first. There is at least one.
    pub series: Vec<Paint>,
    /// For most things, if they do not differ.
    pub main: Paint,
    /// For what is wrong or urgent.
    pub alert: Paint,
    pub text: Tone,
    /// For less important text.
    pub quiet: Tone,
    /// For lines that only separate things.
    pub line: Tone,
    /// A background for a part of the picture.
    pub soft: Tone,
}

/// A colour, and what goes with it, so that nobody needs to work that out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Paint {
    /// For shapes.
    pub colour: Tone,
    /// The same, or as much darker as a thin line needs to be seen.
    pub clear: Tone,
    /// A light background of it, for `text`.
    pub pale: Tone,
    /// A stronger one, for `text` too.
    pub fill: Tone,
    /// Black or white, for text on `colour`.
    pub on: Tone,
}

fn is_empty(palette: &Palette) -> bool {
    *palette == Palette::default()
}

/// The colours that the others are made from. As they are exact, not all are readable as text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Palette {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Colour>,
    /// Readable on the page, as `link` and `quiet` are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<Colour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Colour>,
    /// A background that text is readable on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<Colour>,
}

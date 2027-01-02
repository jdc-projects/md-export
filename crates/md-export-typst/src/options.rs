//! The options of the plugin, and the size of the page.

use std::{ops::RangeInclusive, str::FromStr};

use md_export_contract::{Band, Line, Piece, Problem, RenderRequest};
use md_export_render::{contents_depth, is_dark, wrong};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value, json};
use typst::layout::{Abs, Paper};

use crate::words::{Whole, apart, unbroken};

/// The least width and height that margins may leave, in millimetres.
const LEAST_SPACE: f64 = 10.0;
/// The least margin that page numbers fit in, in millimetres.
const LEAST_FOOTER: f64 = 5.0;
/// What an indent of the text must leave of a line, in points.
const LEAST_LINE: f64 = 200.0;
const FONT_SIZES: RangeInclusive<f64> = 1.0..=100.0;

#[derive(Deserialize)]
pub(crate) struct Options {
    pub(crate) paper: String,
    pub(crate) margin: String,
    pub(crate) font: String,
    pub(crate) font_size: String,
    pub(crate) page_numbers: bool,
    /// Only of images, as is `scale`.
    #[serde(default)]
    pub(crate) pages: String,
    pub(crate) scale: Option<Number>,
    pub(crate) code_theme: String,
    contents_depth: Number,
}

impl Options {
    /// What the template reads, with lengths in points. With `is_whole`, there is one page, as tall as what is in it.
    pub(crate) fn view(&self, is_whole: bool, request: &RenderRequest) -> Result<Value, Problem> {
        let design = request.design.as_ref();
        let paper = Paper::from_str(&self.paper)
            .map_err(|_| wrong("paper", format!("unknown paper {:?}", self.paper)))?;
        let margin = self.margin(&paper, is_whole)?;
        let size = length("font_size", &self.font_size)?.to_pt();
        if !FONT_SIZES.contains(&size) {
            return Err(wrong("font_size", "must be from 1pt to 100pt"));
        }
        let line = (paper.width() - margin * 2.0).to_pt();
        let indent = design.and_then(|design| design.body.as_ref()?.indent);
        // Paper as narrow as that has no room for it.
        let indent = indent
            .map(|indent| indent * size)
            .filter(|indent| line - indent >= LEAST_LINE);
        let has_numbers = self.page_numbers && !is_whole && request.footer.is_none();
        let [top, bottom] = [&request.header, &request.footer].map(|band| {
            let room = band.as_ref().map(|band| Room::of(band, size, line));
            room.unwrap_or_default().within(margin.to_pt())
        });
        let is_dark = is_dark("code_theme", &self.code_theme)?;
        let bands = Abs::pt(top.margin + bottom.margin);
        // A page that is turned has the same margins. Paper that is wide anyway stays as it is.
        let is_upright = !is_whole && paper.width() < paper.height();
        let turned = is_upright.then(|| {
            json!({
                "line": (paper.height() - margin * 2.0).to_pt(),
                "height": (paper.width() - bands).to_pt(),
            })
        });
        Ok(json!({
            "paper": self.paper.to_lowercase(),
            "width": paper.width().to_pt(),
            "margin": margin.to_pt(),
            "line": line,
            "indent": indent.unwrap_or_default(),
            "height": (paper.height() - bands).to_pt(),
            "turned": turned,
            "top": top,
            "bottom": bottom,
            "is_whole": is_whole,
            "font": self.font,
            "font_size": size,
            "page_numbers": has_numbers,
            // For Word, as the core makes the list.
            "contents_depth": contents_depth(&self.contents_depth)?,
            "dark_code": is_dark,
        }))
    }

    fn margin(&self, paper: &Paper, is_whole: bool) -> Result<Abs, Problem> {
        let margin = length("margin", &self.margin)?;
        let space = paper.width().min(paper.height()) - margin * 2.0;
        if margin < Abs::zero() {
            return Err(wrong("margin", "must not be negative"));
        }
        if self.page_numbers && !is_whole && margin < Abs::mm(LEAST_FOOTER) {
            let message =
                format!("needs {LEAST_FOOTER}mm for page numbers, unless `page_numbers` is false");
            return Err(wrong("margin", message));
        }
        if space < Abs::mm(LEAST_SPACE) {
            let message = format!(
                "{:?} does not leave {LEAST_SPACE}mm of the paper",
                self.margin
            );
            return Err(wrong("margin", message));
        }
        Ok(margin)
    }
}

/// Around what is in a header or footer, in points.
const AROUND_BAND: f64 = 11.0;
/// Between it and its line.
const TO_LINE: f64 = 5.0;
/// Of an average character, of the size of text.
const CHARACTER: f64 = 0.5;

/// What a header or footer takes, in points.
#[derive(Clone, Copy, Default, Serialize)]
pub(crate) struct Room {
    /// Of the page on that side, which is more than the usual one if it has to be.
    margin: f64,
    /// From the edge of the paper.
    start: f64,
    /// Of what is in it, without the line.
    height: f64,
    #[serde(skip)]
    bar: f64,
    #[serde(skip)]
    line: f64,
}

impl Room {
    fn of(band: &Band, size: f64, width: f64) -> Self {
        let own = band.size * size;
        let pieces = || {
            [&band.left, &band.middle, &band.right]
                .into_iter()
                .flatten()
        };
        let characters: usize = texts_of(band).map(|text| text.chars().count()).sum();
        let characters = f64::from(u32::try_from(characters).unwrap_or(u32::MAX));
        let is_long = characters * CHARACTER * own > width;
        let text = if is_long { 2.4 * own } else { 1.2 * own };
        let heights = pieces().map(|piece| match piece {
            Piece::Image { image } => image.height,
            _ => text,
        });
        let thickness =
            |line: &Option<Line<_, f64>>| line.as_ref().map(|line| line.width.unwrap_or(0.75));
        Self {
            height: heights.fold(0.0, f64::max),
            bar: thickness(&band.bar).unwrap_or_default(),
            line: thickness(&band.line).map_or(0.0, |line| line + TO_LINE),
            ..Self::default()
        }
    }

    /// In the middle of the margin, or of a larger one.
    fn within(self, usual: f64) -> Self {
        let height = self.height + self.line;
        let least = self.bar
            + if height > 0.0 {
                height + 2.0 * AROUND_BAND
            } else {
                0.0
            };
        let margin = usual.max(least);
        Self {
            margin,
            start: self.bar + (margin - self.bar - height) / 2.0,
            ..self
        }
    }
}

/// A header or footer whose text is in pieces, each with what a line cannot break in it.
pub(crate) fn band(band: &Band, fonts: &Whole) -> Value {
    let mut view = json!(band);
    for side in ["left", "middle", "right"] {
        let pieces = view.get_mut(side).and_then(Value::as_array_mut);
        for piece in pieces.into_iter().flatten() {
            if let Some(text) = piece["text"].as_str() {
                piece["pieces"] = with_words(apart(text, 0, fonts));
            }
        }
    }
    view
}

fn with_words(mut pieces: Value) -> Value {
    for piece in pieces.as_array_mut().into_iter().flatten() {
        let text = piece[1].as_str().unwrap_or_default();
        let words: Vec<_> = unbroken(text).map(|(_, word)| word.to_owned()).collect();
        piece
            .as_array_mut()
            .into_iter()
            .for_each(|piece| piece.push(json!(words)));
    }
    pieces
}

pub(crate) fn texts_of(band: &Band) -> impl Iterator<Item = &str> {
    let pieces = [&band.left, &band.middle, &band.right]
        .into_iter()
        .flatten();
    pieces.filter_map(|piece| match piece {
        Piece::Text { text } => Some(text.as_str()),
        _ => None,
    })
}

type ToLength = fn(f64) -> Abs;

fn length(option: &str, text: &str) -> Result<Abs, Problem> {
    let units: [(&str, ToLength); 4] = [
        ("mm", Abs::mm),
        ("cm", Abs::cm),
        ("in", Abs::inches),
        ("pt", Abs::pt),
    ];
    let read = |(unit, to_length): &(&str, ToLength)| {
        let number: f64 = text.strip_suffix(unit)?.trim_end().parse().ok()?;
        number.is_finite().then(|| to_length(number))
    };
    units.iter().find_map(read).ok_or_else(|| {
        let message = format!("{text:?} is not a length in mm, cm, in or pt, such as \"20mm\"");
        wrong(option, message)
    })
}

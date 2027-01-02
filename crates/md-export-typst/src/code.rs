//! Lines of code as they are drawn: each piece of one look with its colour, and spaces for tabs.

use std::ptr;

use md_export_contract::{CodePiece, Colour, RenderRequest};
use serde::Deserialize;
use serde_json::{Value, json};
use typst::syntax::is_newline;
use unicode_bidi::{BidiClass, bidi_class};
use unicode_segmentation::UnicodeSegmentation;

use crate::words::Whole;

/// The same as in `template/page.typ`.
const TAB_SIZE: usize = 4;
const SPACES: &str = "    ";

pub(crate) struct Colours<'a> {
    fonts: &'a Whole,
    all: &'a [Colour],
    is_dark: bool,
}

impl<'a> Colours<'a> {
    pub(crate) fn of(request: &'a RenderRequest, is_dark: bool, fonts: &'a Whole) -> Self {
        Self {
            fonts,
            all: &request.code_colours,
            is_dark,
        }
    }

    /// The lines of each block of code in this, in pieces, as its `drawn`.
    pub(crate) fn place(&self, view: &mut Value) {
        if view["type"] == "code" {
            view["drawn"] = self.lines(view).into();
            if let Some(data) = view.get_mut("data").and_then(Value::as_object_mut) {
                data.shift_remove("lines"); // which would be there twice
            }
            return;
        }
        let children = view.get_mut("children").and_then(Value::as_array_mut);
        for child in children.into_iter().flatten() {
            self.place(child);
        }
    }

    fn lines(&self, code: &Value) -> Vec<Value> {
        let lines = Vec::<Vec<CodePiece>>::deserialize(&code["data"]["lines"]);
        let lines = lines.unwrap_or_else(|_| {
            let text = code["value"].as_str().unwrap_or_default();
            let plain = |line: &str| CodePiece {
                text: line.into(),
                ..CodePiece::default()
            };
            text.split('\n').map(|line| vec![plain(line)]).collect()
        });
        let lines = lines.iter().flat_map(|line| self.line(line));
        lines.map(Value::from).collect()
    }

    /// Typst has more ends of lines than others.
    fn line(&self, line: &[CodePiece]) -> Vec<Vec<Value>> {
        let whole: String = line.iter().map(|piece| &*piece.text).collect();
        let ends = line.iter().scan(0, |end, piece| {
            *end += piece.text.len();
            Some(*end)
        });
        let ends: Vec<_> = ends.collect();
        let mut start = 0;
        let lines = whole.split_inclusive(is_newline).map(|text| {
            let from = start;
            start += text.len();
            let text = text.trim_end_matches(is_newline);
            let drawn = drawn_in(text, self.fonts, |at| {
                &line[ends.partition_point(|end| *end <= from + at)]
            });
            drawn.iter().map(|drawn| self.piece(drawn)).collect()
        });
        let mut lines: Vec<_> = lines.collect();
        // Another line starts after the last end of one.
        if whole.chars().next_back().is_none_or(is_newline) {
            lines.push(vec![]);
        }
        lines
    }

    fn piece(
        &self,
        Drawn {
            text, piece, font, ..
        }: &Drawn<'_>,
    ) -> Value {
        let colour = piece.colour.and_then(|colour| self.all.get(colour));
        let tone = colour.map(|colour| {
            if self.is_dark {
                colour.dark()
            } else {
                colour.light()
            }
        });
        let mut view = json!({
            "text": text,
            "colour": tone,
            "bold": piece.bold,
            "italic": piece.italic,
            "underline": piece.underline,
        });
        if let Some(font) = font {
            view["font"] = (*font).into();
        }
        view
    }
}

/// Text of one piece in one direction. With both in it, a PDF would have its words in another order.
struct Drawn<'a> {
    text: String,
    piece: &'a CodePiece,
    is_rtl: bool,
    font: Option<&'a str>,
}

/// The text of a line of code, with the piece at each byte of it.
fn drawn_in<'a>(
    line: &str,
    fonts: &'a Whole,
    piece_at: impl Fn(usize) -> &'a CodePiece,
) -> Vec<Drawn<'a>> {
    let mut all: Vec<Drawn<'_>> = vec![];
    for (at, text) in expand_tabs(line) {
        let piece = piece_at(at);
        let is_rtl = text.chars().any(is_rtl);
        let font = fonts.get(text).map(String::as_str);
        let last = all.last_mut();
        match last
            .filter(|last| (last.is_rtl, last.font) == (is_rtl, font) && ptr::eq(last.piece, piece))
        {
            Some(last) => last.text.push_str(text),
            None => all.push(Drawn {
                text: text.into(),
                piece,
                is_rtl,
                font,
            }),
        }
    }
    all
}

fn is_rtl(character: char) -> bool {
    matches!(
        bidi_class(character),
        BidiClass::R | BidiClass::AL | BidiClass::AN
    )
}

/// Each character of a line as Typst draws it, with spaces for a tab, and where it was. It must have all of the line, as a
/// colour may start between a letter and its accent.
pub(crate) fn expand_tabs(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut column = 0;
    line.grapheme_indices(true).map(move |(at, character)| {
        let is_tab = character == "\t";
        let width = if is_tab {
            TAB_SIZE - column % TAB_SIZE
        } else {
            1
        };
        column += width;
        (at, if is_tab { &SPACES[..width] } else { character })
    })
}

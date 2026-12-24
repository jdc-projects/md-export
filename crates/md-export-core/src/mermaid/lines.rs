//! Places the parts of a line that need different fonts.
//!
//! Typst's SVG library loses or misplaces characters around joined emoji when a line mixes fonts, unless
//! each part has a position of its own.

use std::ops::Range;

use quick_xml::{
    Writer,
    events::{BytesEnd, BytesStart, BytesText, Event},
};
use unicode_bidi::{BidiInfo, Level};

use super::labels::{Element, main_font};
use crate::fonts::{Run, runs};

pub(super) enum Item {
    Tag(Event<'static>),
    Piece(Piece),
    /// Text that is not drawn.
    Other(String),
}

/// Text with one style.
pub(super) struct Piece {
    pub(super) text: String,
    pub(super) element: Element,
    /// Where the line starts, if this starts one.
    pub(super) start: Option<f64>,
    /// How far this is moved from where it would be.
    pub(super) shift: f64,
}

/// Part of a piece, in one font and direction.
struct Part {
    piece: usize,
    at: usize,
    run: Run,
    is_backwards: bool,
    x: Option<f64>,
}

type Output = Writer<Vec<u8>>;

pub(super) fn write_lines(writer: &mut Output, items: &mut Vec<Item>) -> Result<(), String> {
    let pieces: Vec<&Piece> = items
        .iter()
        .filter_map(|item| match item {
            Item::Piece(piece) => Some(piece),
            _ => None,
        })
        .collect();
    let mut parts = vec![];
    let mut first = 0;
    for line in pieces.chunk_by(|_, next| next.start.is_none()) {
        parts.extend(place(line).into_iter().map(|part| Part {
            piece: part.piece + first,
            ..part
        }));
        first += line.len();
    }
    let mut parts = parts.into_iter().peekable();
    let mut index = 0;
    for item in std::mem::take(items) {
        match item {
            Item::Tag(event) => write(writer, event)?,
            Item::Other(text) => write(writer, Event::Text(BytesText::new(&text)))?,
            Item::Piece(piece) => {
                while let Some(part) = parts.next_if(|part| part.piece == index) {
                    write_part(writer, &part, &piece.element)?;
                }
                index += 1;
            }
        }
    }
    Ok(())
}

fn write(writer: &mut Output, event: Event<'_>) -> Result<(), String> {
    writer.write_event(event).map_err(|e| e.to_string())
}

fn write_part(writer: &mut Output, part: &Part, element: &Element) -> Result<(), String> {
    // On its own, a part would have its last space or full stop on the right.
    let is_marked =
        part.x.is_some() && part.is_backwards && part.run.text.contains(char::is_alphabetic);
    let mark = if is_marked { "\u{200f}" } else { "" };
    let text = format!("{mark}{}{mark}", part.run.text);
    let text = Event::Text(BytesText::new(&text));
    let mut tag = BytesStart::new("tspan");
    if let Some(x) = part.x {
        tag.push_attribute(("x", format!("{x:.3}").as_str()));
        tag.push_attribute(("text-anchor", "start"));
        tag.push_attribute(("xml:space", "preserve"));
    }
    if part.run.family != main_font(element.is_mono) {
        tag.push_attribute(("font-family", part.run.family.as_str()));
    }
    if tag.attributes().next().is_none() {
        return write(writer, text);
    }
    write(writer, Event::Start(tag))?;
    write(writer, text)?;
    write(writer, Event::End(BytesEnd::new("tspan")))
}

/// The parts of a line in the order of its text, with positions if they need more than one font.
fn place(line: &[&Piece]) -> Vec<Part> {
    let mut parts = split(line);
    let mixed = parts
        .windows(2)
        .any(|two| two[0].run.family != two[1].run.family);
    let is_sized = line.iter().all(|piece| piece.element.size.is_some());
    if mixed && is_sized {
        let width = |part: &Part| {
            let element = &line[part.piece].element;
            let letters = u32::try_from(part.run.text.chars().count()).unwrap_or_default();
            part.run.width(element.style) * element.size.unwrap_or_default()
                + element.spacing * f64::from(letters)
        };
        let widths: Vec<f64> = parts.iter().map(width).collect();
        let shifts: f64 = line.iter().map(|piece| piece.shift).sum();
        let total = widths.iter().sum::<f64>() + shifts;
        let mut x = line[0].start.unwrap_or_default() - total * line[0].element.anchor;
        for (part, width) in parts.iter_mut().zip(widths) {
            // The part's own tag still moves it by the shift.
            part.x = Some(x);
            x += width;
            if part.at == 0 {
                x += line[part.piece].shift;
            }
        }
    }
    parts.sort_by_key(|part| (part.piece, part.at));
    parts
}

/// The parts of a line from left to right.
fn split(line: &[&Piece]) -> Vec<Part> {
    let text: String = line.iter().map(|piece| piece.text.as_str()).collect();
    let info = BidiInfo::new(&text, Some(Level::ltr()));
    let mut parts = vec![];
    for paragraph in &info.paragraphs {
        let (levels, directions) = info.visual_runs(paragraph, paragraph.range.clone());
        for range in directions {
            let is_backwards = levels[range.start].is_rtl();
            let mut found = split_range(line, range, is_backwards);
            if is_backwards {
                found.reverse();
            }
            parts.extend(found);
        }
    }
    parts
}

fn split_range(line: &[&Piece], range: Range<usize>, is_backwards: bool) -> Vec<Part> {
    let mut parts = vec![];
    let mut before = 0;
    for (index, piece) in line.iter().enumerate() {
        let start = range.start.max(before) - before;
        let end = range.end.min(before + piece.text.len()).max(before) - before;
        before += piece.text.len();
        if start >= end {
            continue;
        }
        let mut at = start;
        let main = main_font(piece.element.is_mono);
        for run in runs(&piece.text[start..end], main, piece.element.style) {
            let next = at + run.text.len();
            parts.push(Part {
                piece: index,
                at,
                run,
                is_backwards,
                x: None,
            });
            at = next;
        }
    }
    parts
}

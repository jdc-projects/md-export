//! What letters with marks say in a PDF, for those who listen to it, search it or copy from it.

use std::ops::Range;

use typst::{
    layout::{Abs, Frame, FrameItem},
    model::Document,
    syntax::Span,
    text::{FontInstance, TextItem},
};
use typst_layout::PagedDocument;
use unicode_bidi::{BidiClass, bidi_class};
use unicode_normalization::UnicodeNormalization;

/// A shape: its item, and what it says.
struct Shape {
    /// Its number among those with text, as a line through a letter is an item too.
    item: usize,
    font: FontInstance,
    size: Abs,
    /// In its font.
    id: u16,
    place: (Span, u16),
    width: f64,
    text: String,
    /// Whether it is before the letters that come first, as from right to left.
    is_backwards: bool,
}

/// Typst has an item for each height at which there is something, so a letter and its marks are in several, each with the
/// text of all. Here each shape gets its own part of that, or a PDF would have it several times. So does each shape of a
/// letter that is in one item, or all but the first would have no text, which the rules for accessible PDFs forbid.
pub(crate) fn once(document: PagedDocument) -> PagedDocument {
    if !document.pages().iter().any(|page| has_pieces(&page.frame)) {
        return document;
    }
    let pages = document.pages().iter().cloned().map(|mut page| {
        if has_pieces(&page.frame) {
            divide(&mut page.frame);
        }
        page
    });
    PagedDocument::new(pages.collect(), document.info().clone())
}

/// Whether a letter with a mark is drawn as more than one shape, as most are not.
fn has_pieces(frame: &Frame) -> bool {
    let mut last = None;
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(group) => has_pieces(&group.frame),
        FrameItem::Text(text) => text.glyphs.iter().any(|glyph| {
            let is_again = last.replace(glyph.span) == Some(glyph.span);
            is_again && is_marked(&text.text[glyph.range()])
        }),
        _ => false,
    })
}

/// Also by a mark that is part of a letter, as the font may draw that as two shapes.
fn is_marked(text: &str) -> bool {
    text.nfd().any(is_mark)
}

fn is_mark(character: char) -> bool {
    bidi_class(character) == BidiClass::NSM
}

fn is_direction(character: char) -> bool {
    use BidiClass::{FSI, LRE, LRI, LRO, PDF, PDI, RLE, RLI, RLO};
    let class = bidi_class(character);
    matches!(class, FSI | LRE | LRI | LRO | PDF | PDI | RLE | RLI | RLO)
}

fn divide(frame: &mut Frame) {
    let mut shapes = vec![];
    let texts = frame.items().filter_map(|(_, item)| match item {
        FrameItem::Text(text) => Some(text),
        _ => None,
    });
    for (number, text) in texts.enumerate() {
        if is_marked(&text.text) {
            shapes.extend(shapes_of(number, text));
        }
    }
    shapes.chunk_by_mut(is_same).for_each(divide_letters);
    let mut shapes = shapes.into_iter().peekable();
    let mut number = 0;
    frame.retain(|item| {
        match item {
            FrameItem::Group(group) => divide(&mut group.frame),
            FrameItem::Text(text) => {
                let own = std::iter::from_fn(|| shapes.next_if(|shape| shape.item == number));
                let (texts, is_backwards): (Vec<_>, Vec<_>) =
                    own.map(|shape| (shape.text, shape.is_backwards)).unzip();
                write(text, &texts, is_backwards.contains(&true));
                number += 1;
            }
            _ => {}
        }
        true
    });
}

/// Whether two shapes that follow each other may be of one letter. A place is only one in its own piece of text, so another
/// letter can have the same.
fn is_same(one: &Shape, next: &Shape) -> bool {
    let is_near = next.item - one.item <= 1;
    let looks_same = one.font == next.font && one.size == next.size;
    is_near && looks_same && one.place == next.place && one.text == next.text
}

fn shapes_of(item: usize, text: &TextItem) -> impl Iterator<Item = Shape> {
    let starts = || text.glyphs.iter().map(|glyph| glyph.range.start);
    let is_backwards = starts().next() > starts().next_back();
    text.glyphs.iter().map(move |glyph| Shape {
        item,
        font: text.font.clone(),
        size: text.size,
        id: glyph.id,
        place: glyph.span,
        width: glyph.x_advance.get(),
        text: text.text[usize::from(glyph.range.start)..usize::from(glyph.range.end)].into(),
        is_backwards,
    })
}

/// As not every text tells where it is from, the same letter may be there again, such as in a second line that says the same.
fn divide_letters(letters: &mut [Shape]) {
    let ids: Vec<_> = letters.iter().map(|shape| shape.id).collect();
    let is_again = |count: &usize| ids.chunks(*count).all(|one| *one == ids[..*count]);
    let count = (1..ids.len()).find(is_again).unwrap_or(ids.len());
    let text = &letters[0].text;
    let is_arabic = text
        .chars()
        .any(|letter| bidi_class(letter) == BidiClass::AL);
    let marks = text.chars().filter(|character| is_mark(*character)).count();
    if is_arabic && count > marks + 1 {
        // It has another shape there. Each has its marks before it, which have no width in most fonts.
        let is_one = |one: &Shape, _: &Shape| one.width == 0.0;
        letters.chunk_by_mut(is_one).for_each(divide_letter);
    } else {
        letters.chunks_mut(count).for_each(divide_letter);
    }
}

/// The last marks go to the shapes besides the letter, which is the first, or the last from right to left. The letter keeps
/// the rest, such as an Arabic one that is joined to it. Nothing changes if there are fewer marks, also with those that are
/// part of the letter as in `ǜ`, or if marks may be what joins letters, as in Hindi.
fn divide_letter(letter: &mut [Shape]) {
    let is_backwards = letter[0].width < letter[letter.len() - 1].width;
    let count = letter.len() - 1;
    let text = &letter[0].text;
    let Some(mut parts) =
        divide_text(text.chars(), count).or_else(|| divide_text(text.nfd(), count))
    else {
        return;
    };
    if is_backwards {
        parts.reverse();
    }
    for (shape, part) in letter.iter_mut().zip(parts) {
        shape.text = part;
        shape.is_backwards |= is_backwards;
    }
}

/// The letter, and as many of its last marks, each with the joiners and signs of direction after it, which nobody sees.
fn divide_text(text: impl Iterator<Item = char>, count: usize) -> Option<Vec<String>> {
    let text: Vec<_> = text.collect();
    let is_joiner =
        |character: char| bidi_class(character) == BidiClass::BN || is_direction(character);
    let is_letter = |character: &char| !is_mark(*character) && !is_joiner(*character);
    let mut letters = text.iter().copied().filter(is_letter);
    let can_divide =
        letters.clone().count() == 1 || letters.all(|letter| bidi_class(letter) == BidiClass::AL);
    if !can_divide {
        return None;
    }
    let marks = (1..text.len()).rev().filter(|at| is_mark(text[*at]));
    let marks: Vec<_> = marks.take(count).collect();
    if marks.len() < count {
        return None;
    }
    let mut parts = vec![String::new()];
    for (at, character) in text.into_iter().enumerate() {
        if marks.contains(&at) {
            parts.push(character.into());
            continue;
        }
        let own = if is_joiner(character) {
            parts.len() - 1
        } else {
            0
        };
        parts[own].push(character);
    }
    Some(parts)
}

/// Gives each shape of an item its text, in the order that the text had.
fn write(item: &mut TextItem, texts: &[String], is_backwards: bool) {
    let before = item.text.clone();
    let text_of = |range: &Range<u16>| &before[usize::from(range.start)..usize::from(range.end)];
    let mut glyphs: Vec<_> = item.glyphs.iter_mut().zip(texts).collect();
    if glyphs
        .iter()
        .all(|(glyph, text)| text_of(&glyph.range) == *text)
    {
        return;
    }
    if is_backwards {
        glyphs.reverse();
    }
    item.text.clear();
    let mut last = None; // as several shapes can share a letter that is not divided
    for (glyph, text) in glyphs {
        let old = glyph.range.clone();
        let start = item.text.len();
        glyph.range = match last {
            Some((range, new)) if range == old && text_of(&old) == *text => new,
            _ => {
                item.text.push_str(text);
                // Hardly longer than the text was, which is far from as long as such a number can tell.
                let place = |at| u16::try_from(at).unwrap_or(u16::MAX);
                place(start)..place(item.text.len())
            }
        };
        last = Some((old, glyph.range.clone()));
    }
}

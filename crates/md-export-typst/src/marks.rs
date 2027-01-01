//! What letters with marks say in a PDF, for those who listen to it, search it or copy from it.

use std::ops::Range;

use typst::{
    layout::{Frame, FrameItem},
    model::Document,
    syntax::Span,
    text::TextItem,
};
use typst_layout::PagedDocument;
use unicode_bidi::{BidiClass, bidi_class};

/// A shape: its item, and what it says.
struct Shape {
    item: usize,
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
    if !document.pages().iter().any(|page| has_marks(&page.frame)) {
        return document;
    }
    let pages = document.pages().iter().cloned().map(|mut page| {
        if has_marks(&page.frame) {
            divide(&mut page.frame);
        }
        page
    });
    PagedDocument::new(pages.collect(), document.info().clone())
}

fn has_marks(frame: &Frame) -> bool {
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(group) => has_marks(&group.frame),
        FrameItem::Text(text) => text.text.chars().any(is_mark),
        _ => false,
    })
}

fn is_mark(character: char) -> bool {
    bidi_class(character) == BidiClass::NSM
}

fn divide(frame: &mut Frame) {
    let mut shapes = vec![];
    for (number, (_, item)) in frame.items().enumerate() {
        if let FrameItem::Text(text) = item
            && text.text.chars().any(is_mark)
        {
            shapes.extend(shapes_of(number, text));
        }
    }
    let is_same = |one: &Shape, next: &Shape| one.place == next.place && one.text == next.text;
    for letters in shapes.chunk_by_mut(is_same) {
        let count = shapes_in_one(letters);
        letters.chunks_mut(count).for_each(divide_letter);
    }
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
            }
            _ => {}
        }
        number += 1;
        true
    });
}

fn shapes_of(item: usize, text: &TextItem) -> impl Iterator<Item = Shape> {
    let starts = || text.glyphs.iter().map(|glyph| glyph.range.start);
    let is_backwards = starts().next() > starts().next_back();
    text.glyphs.iter().map(move |glyph| Shape {
        item,
        id: glyph.id,
        place: glyph.span,
        width: glyph.x_advance.get(),
        text: text.text[usize::from(glyph.range.start)..usize::from(glyph.range.end)].into(),
        is_backwards,
    })
}

/// As not every text tells where it is from, the same letter may be there again, such as in a second line that says the same.
fn shapes_in_one(letters: &[Shape]) -> usize {
    let is_first = |shape: &Shape| shape.id == letters[0].id;
    let again = letters.iter().skip(1).position(is_first);
    let count = again.map_or(letters.len(), |at| at + 1);
    let mut all = letters.chunks(count);
    let is_same = |one: &[Shape]| {
        let ids = |shapes: &[Shape]| shapes.iter().map(|shape| shape.id).collect::<Vec<_>>();
        ids(one) == ids(&letters[..count])
    };
    if all.all(is_same) {
        count
    } else {
        letters.len()
    }
}

/// The last marks go to the shapes besides the letter, which is the first, or the last from right to left. The letter keeps
/// the rest, such as an Arabic one that is joined to it. Nothing changes if there are fewer marks, or if marks may be what joins
/// letters, as in Hindi.
fn divide_letter(letter: &mut [Shape]) {
    // Which mark is which shape is then not clear.
    let is_again = |(at, shape): (usize, &Shape)| letter[..at].iter().any(|own| own.id == shape.id);
    if letter.iter().enumerate().any(is_again) {
        return;
    }
    let text = &letter[0].text;
    let is_backwards = letter[0].width < letter[letter.len() - 1].width;
    let marks = text.char_indices().rev();
    let marks = marks.filter(|(at, character)| *at > 0 && is_mark(*character));
    let marks: Vec<_> = marks.take(letter.len() - 1).collect();
    let mut letters = text.chars().filter(|character| !is_mark(*character));
    let is_one = letters.clone().count() == 1;
    let can_divide = is_one || letters.all(|letter| bidi_class(letter) == BidiClass::AL);
    if marks.len() + 1 < letter.len() || !can_divide {
        return;
    }
    let is_own = |(at, _): &(usize, char)| !marks.iter().any(|(mark, _)| mark == at);
    let own = text.char_indices().filter(is_own);
    let own: String = own.map(|(_, character)| character).collect();
    let marks = marks.iter().rev().map(|(_, mark)| mark.to_string());
    let mut parts: Vec<_> = [own].into_iter().chain(marks).collect();
    if is_backwards {
        parts.reverse();
    }
    for (shape, part) in letter.iter_mut().zip(parts) {
        shape.text = part;
        shape.is_backwards |= is_backwards;
    }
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
                // No longer than the text was, which is as long as such a number can tell.
                let place = |at| u16::try_from(at).unwrap_or(u16::MAX);
                place(start)..place(item.text.len())
            }
        };
        last = Some((old, glyph.range.clone()));
    }
}

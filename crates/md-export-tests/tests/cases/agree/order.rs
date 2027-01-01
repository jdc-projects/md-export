//! Text from right to left in a PDF, in reading order. A PDF has the words of a line in the order from left to right,
//! and programs that read it go by where they are.

use std::collections::BTreeMap;

use pdf_extract::{Dictionary, Document, Object, ObjectId};
use unicode_bidi::{BidiClass, bidi_class};

use super::{is_unseen, pdf::Marked};
use crate::pdf::squeeze;

/// How far a mark can be above or below its letter, for each unit of the size of the font.
const SAME_LINE: f32 = 0.8;

/// Where something is drawn.
#[derive(Clone, Copy)]
pub(super) struct Spot {
    pub(super) x: f32,
    pub(super) y: f32,
    /// Of its font.
    pub(super) size: f32,
}

pub(super) type Spots = BTreeMap<(ObjectId, i64), Spot>;

/// What the page says, which tells where text in the other direction starts anew. A PDF does not.
pub(super) struct Expected {
    pub(super) text: String,
    pub(super) anew: Anew,
}

/// Where that may be.
#[derive(Clone, Copy)]
pub(super) enum Anew {
    /// All of the page goes from right to left.
    Nowhere,
    /// Signs can have the direction of the page, from left to right.
    AtSigns,
    /// It has characters that cannot be seen and change the direction.
    Anywhere,
}

/// Sorts what each element has directly in it.
pub(super) fn sort(pdf: &Document, spots: &Spots, marked: &mut Marked, expected: &Expected) {
    for element in pdf.objects.values() {
        let element = element.as_dict().ok();
        let Some(element) = element.filter(|element| element.has(b"K") && !is_style(element))
        else {
            continue;
        };
        for places in places_in(pdf, element, None).split(Option::is_none) {
            let pieces = places
                .iter()
                .flatten()
                .filter_map(|place| Some((*place, *spots.get(place)?, marked.get(place)?.clone())));
            sort_pieces(&pieces.collect::<Vec<_>>(), marked, expected);
        }
    }
}

/// Of the text in an element, with nothing for each other element between.
fn places_in(
    pdf: &Document,
    element: &Dictionary,
    page: Option<ObjectId>,
) -> Vec<Option<(ObjectId, i64)>> {
    let own = element.get(b"Pg").and_then(Object::as_reference);
    let page = own.map_or(page, Some);
    let Ok(children) = element.get_deref(b"K", pdf) else {
        return vec![];
    };
    let alone = std::slice::from_ref(children);
    let children = children.as_array().map_or(alone, Vec::as_slice);
    let places = children
        .iter()
        .flat_map(|child| match pdf.dereference(child) {
            Ok((_, Object::Integer(number))) => vec![page.map(|page| (page, *number))],
            Ok((_, Object::Dictionary(child))) if is_style(child) => places_in(pdf, child, page),
            _ => vec![None],
        });
    places.collect()
}

/// Whether it only tells how text looks. Each piece can be in one of its own.
fn is_style(element: &Dictionary) -> bool {
    let kind = element.get(b"S").and_then(Object::as_name);
    kind.is_ok_and(|kind| [&b"Span"[..], b"Strong", b"Em", b"Code"].contains(&kind))
}

type Piece = ((ObjectId, i64), Spot, String);

fn sort_pieces(pieces: &[Piece], marked: &mut Marked, expected: &Expected) {
    let mut before = String::new();
    let mut rest = pieces;
    for together in pieces.chunk_by(is_backwards) {
        rest = &rest[together.len()..];
        // Of text that is not in order yet, nothing is known.
        let after = rest.first().map(|(.., text)| text.as_str());
        let after = after.filter(|text| text.chars().any(is_forwards));
        let texts: Vec<_> = together.iter().map(|(.., text)| text.as_str()).collect();
        let order = Order {
            expected,
            before: &before,
            after: after.unwrap_or_default(),
        };
        let texts = order.of(&texts);
        before.push_str(&texts.concat());
        for ((place, ..), text) in together.iter().zip(texts) {
            marked.insert(*place, text.into());
        }
    }
}

/// Whether the next is further right in the same line, and neither is from left to right.
fn is_backwards((_, spot, text): &Piece, (_, next, next_text): &Piece) -> bool {
    (spot.y - next.y).abs() < SAME_LINE * spot.size
        && spot.x <= next.x
        && !text.chars().chain(next_text.chars()).any(is_forwards)
}

/// Of pieces that are next to each other.
struct Order<'a> {
    expected: &'a Expected,
    before: &'a str,
    after: &'a str,
}

impl Order<'_> {
    fn of<'a>(&self, texts: &[&'a str]) -> Vec<&'a str> {
        if !texts.iter().any(|text| is_right_to_left(text)) {
            return texts.to_vec();
        }
        let all = || texts.iter().rev().copied().collect();
        self.in_parts(texts, vec![]).unwrap_or_else(all)
    }

    /// As few parts as the page allows, each from its end.
    fn in_parts<'a>(&self, texts: &[&'a str], found: Vec<&'a str>) -> Option<Vec<&'a str>> {
        let after = if texts.is_empty() { self.after } else { "" };
        let whole = [self.before, &found.concat(), after].concat();
        let whole = squeeze(&whole).replace(is_unseen, "");
        if !self.expected.text.contains(&whole) {
            return None;
        }
        if texts.is_empty() {
            return Some(found);
        }
        let ends = (1..=texts.len()).rev();
        let mut ends = ends.filter(|end| {
            let (part, rest) = texts.split_at(*end);
            rest.is_empty()
                || match self.expected.anew {
                    Anew::Nowhere => false,
                    Anew::AtSigns => can_end(part, rest),
                    Anew::Anywhere => true,
                }
        });
        ends.find_map(|end| {
            let (part, rest) = texts.split_at(end);
            let part = part.iter().rev().copied();
            self.in_parts(rest, found.iter().copied().chain(part).collect())
        })
    }
}

/// Whether there is a sign that can: before or after all letters from right to left, or a bracket.
fn can_end(part: &[&str], rest: &[&str]) -> bool {
    let has_none = |texts: &[&str]| !texts.iter().any(|text| is_right_to_left(text));
    let is_bracket = |text: &&str| text.contains(['(', ')', '[', ']', '{', '}']);
    has_none(part) || has_none(rest) || part.last().is_some_and(is_bracket) || is_bracket(&rest[0])
}

/// Has the marks of a lam after the alef that is joined to it, as the two are one shape in a PDF.
pub(super) fn join(text: &str) -> String {
    let mut parts = text.split('ل');
    let mut joined = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let rest = part.trim_start_matches(is_mark);
        let (marks, rest) = part.split_at(part.len() - rest.len());
        let alef = rest.chars().next().filter(|c| "اأإآ".contains(*c));
        let alef = alef.map_or_default(String::from);
        joined.extend(["ل", &alef, marks, &rest[alef.len()..]]);
    }
    joined
}

fn is_mark(character: char) -> bool {
    bidi_class(character) == BidiClass::NSM
}

pub(super) fn is_right_to_left(text: &str) -> bool {
    let mut classes = text.chars().map(bidi_class);
    classes.any(|class| matches!(class, BidiClass::R | BidiClass::AL))
}

fn is_forwards(character: char) -> bool {
    matches!(
        bidi_class(character),
        BidiClass::L | BidiClass::EN | BidiClass::AN
    )
}

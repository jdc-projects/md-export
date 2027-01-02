//! Text from right to left in a PDF, in reading order. A PDF has the words of a line in the order from left to right,
//! and programs that read it go by where they are.

use std::collections::{BTreeMap, BTreeSet};

use pdf_extract::{Dictionary, Document, Object, ObjectId};
use unicode_bidi::{BidiClass, bidi_class};

use super::{is_unseen, marks_apart, pdf::Marked};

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
    pub(super) text: Spelled,
    /// The text of each, by number.
    pub(super) notes: BTreeMap<String, Spelled>,
    pub(super) anew: Anew,
}

/// A text as it is, and with each lam [joined](join) to its alef, which is as long. A PDF has either.
pub(super) struct Spelled(String, String);

impl Spelled {
    pub(super) fn of(text: &str) -> Self {
        Self(text.into(), join(text))
    }
}

/// What is left of it from a place on.
#[derive(Clone, Copy)]
struct Rest<'a>(&'a str, &'a str);

impl Rest<'_> {
    /// What is left after a text, if it starts with that.
    fn after(self, text: &str) -> Option<Self> {
        let text = marks_apart(text).replace(is_unseen, "");
        let (start, rest) = self.0.split_at_checked(text.len())?;
        let (joined_start, joined_rest) = self.1.split_at_checked(text.len())?;
        let is_same = join(start) == join(&text) || joined_start == text;
        is_same.then_some(Self(rest, joined_rest))
    }
}

/// Where each marked part is: in the note of a number or in the document, and after how much of its text. That is so in any
/// order of what is before it in its line.
pub(super) type Starts = BTreeMap<(ObjectId, i64), (Option<String>, usize)>;

impl Expected {
    /// What comes at a place, and after it.
    fn after(&self, starts: &Starts, place: (ObjectId, i64)) -> Option<Rest<'_>> {
        let (note, at) = starts.get(&place)?;
        let text = match note {
            Some(number) => self.notes.get(number)?,
            None => &self.text,
        };
        Some(Rest(text.0.get(*at..)?, text.1.get(*at..)?))
    }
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
    /// They turn letters around, of which a mark can then be far from its letter.
    Forced,
}

/// Sorts what each element has directly in it.
pub(super) fn sort(
    pdf: &Document,
    spots: &Spots,
    marked: &mut Marked,
    expected: &Expected,
    starts: &Starts,
) {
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
            sort_pieces(&pieces.collect::<Vec<_>>(), marked, expected, starts);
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
            // On another page than what is before it.
            Ok((_, Object::Dictionary(child))) if child.has(b"MCID") => {
                let own = child.get(b"Pg").and_then(Object::as_reference);
                let number = child.get(b"MCID").and_then(Object::as_i64);
                vec![own.map_or(page, Some).zip(number.ok())]
            }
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

fn sort_pieces(pieces: &[Piece], marked: &mut Marked, expected: &Expected, starts: &Starts) {
    let is_forced = matches!(expected.anew, Anew::Forced);
    for together in pieces.chunk_by(|one, next| is_forced || is_backwards(one, next)) {
        let texts: Vec<_> = together.iter().map(|(.., text)| text.as_str()).collect();
        let page = expected.after(starts, together[0].0);
        let sorted = match expected.anew {
            Anew::Forced => page.and_then(|page| with_same_letters(page, &texts)),
            _ if !texts.iter().any(|text| is_right_to_left(text)) => continue,
            anew => page.and_then(|page| in_parts(page, &texts, anew, &mut BTreeSet::new())),
        };
        // If the page says something else, that shows more clearly in the usual order.
        let usual = || match expected.anew {
            Anew::Forced => texts.clone(),
            _ => texts.iter().rev().copied().collect(),
        };
        let sorted = sorted.unwrap_or_else(usual);
        for ((place, ..), text) in together.iter().zip(sorted) {
            marked.insert(*place, text.into());
        }
    }
}

/// Whether the next is further right in the same line, and neither is from left to right.
fn is_backwards((page, spot, text): &Piece, (next_page, next, next_text): &Piece) -> bool {
    page.0 == next_page.0
        && (spot.y - next.y).abs() < SAME_LINE * spot.size
        && spot.x <= next.x
        && !text.chars().chain(next_text.chars()).any(is_forwards)
}

/// As few parts as the page allows, each from its end. `dead` has how many texts were left where no way went on, as there
/// would be too many ways to try.
fn in_parts<'a>(
    page: Rest,
    texts: &[&'a str],
    anew: Anew,
    dead: &mut BTreeSet<usize>,
) -> Option<Vec<&'a str>> {
    if texts.is_empty() {
        return Some(vec![]);
    }
    if dead.contains(&texts.len()) {
        return None;
    }
    let found = (1..=texts.len()).rev().find_map(|end| {
        let (part, rest) = texts.split_at(end);
        let can_be = match anew {
            Anew::Nowhere => false,
            Anew::AtSigns => can_end(part, rest),
            Anew::Anywhere | Anew::Forced => true,
        };
        if !rest.is_empty() && !can_be {
            return None;
        }
        let mut part: Vec<_> = part.iter().rev().copied().collect();
        let page = page.after(&part.concat())?;
        part.extend(in_parts(page, rest, anew, dead)?);
        Some(part)
    });
    if found.is_none() {
        dead.insert(texts.len());
    }
    found
}

/// In the order of the page, all as the first text.
fn with_same_letters<'a>(page: Rest<'a>, texts: &[&'a str]) -> Option<Vec<&'a str>> {
    let all = marks_apart(&texts.concat()).replace(is_unseen, "");
    let start = page.0.get(..all.len())?;
    let sorted = |text: &str| {
        let mut letters: Vec<_> = text.chars().collect();
        letters.sort_unstable();
        letters
    };
    let mut found = vec![""; texts.len()];
    found[0] = start;
    (sorted(start) == sorted(&all)).then_some(found)
}

/// Whether there is a sign that can: before or after all letters from right to left, or a bracket, also with others between.
fn can_end(part: &[&str], rest: &[&str]) -> bool {
    let has_none = |texts: &[&str]| !texts.iter().any(|text| is_right_to_left(text));
    let is_sign = |text: &&&str| !is_right_to_left(text);
    let before = part.iter().rev().take_while(is_sign);
    let mut signs = before.chain(rest.iter().take_while(is_sign));
    let has_bracket = signs.any(|text| text.contains(['(', ')', '[', ']', '{', '}']));
    has_none(part) || has_none(rest) || has_bracket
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

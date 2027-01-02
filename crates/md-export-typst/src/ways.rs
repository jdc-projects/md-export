//! Which way each piece of text runs, for Word: it draws a sign by the run that it is in.

use serde_json::Value;
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

use crate::words::is_key;

/// What stands for code or a key, the number of a page, a note or picture, and the end of a line.
const CODE: char = 'a';
const NUMBER: char = '1';
const OTHER: char = '\u{fffc}';
const BREAK: char = '\u{2028}';

const INLINE: [&str; 10] = [
    "text",
    "inlineCode",
    "emphasis",
    "strong",
    "delete",
    "link",
    "span",
    "break",
    "image",
    "footnoteReference",
];

/// Gives each text below it `ways`, if any of it runs from right to left. `is_reversed` is for the document.
pub(crate) fn mark(node: &mut Value, is_reversed: bool) {
    if let Some(title) = node.pointer("/attributes/title").and_then(Value::as_str)
        && let Some(ways) = of(title, is_reversed)
    {
        node["title_ways"] = ways;
    }
    let lines = node.get_mut("drawn").and_then(Value::as_array_mut);
    for piece in lines
        .into_iter()
        .flatten()
        .filter_map(Value::as_array_mut)
        .flatten()
    {
        mark_code(piece, "text");
    }
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    if children.iter().any(|child| INLINE.contains(&kind(child))) {
        mark_line(children, is_reversed);
    } else {
        for child in children {
            mark(child, is_reversed);
        }
    }
}

/// The same for a part of a header or footer.
pub(crate) fn mark_line(pieces: &mut [Value], is_reversed: bool) {
    let mut line = String::new();
    for piece in &mut *pieces {
        read(piece, &mut line);
    }
    if !can_differ(&line, is_reversed) {
        return;
    }
    let mut ways = ways(&line, is_reversed).into_iter();
    for piece in pieces {
        give(piece, &mut ways);
    }
}

/// The lengths in UTF-16 of what runs from left to right and from right to left, in turn.
pub(crate) fn of(text: &str, is_reversed: bool) -> Option<Value> {
    if !can_differ(text, is_reversed) {
        return None;
    }
    lengths(text, &mut ways(text, is_reversed).into_iter())
}

fn kind(node: &Value) -> &str {
    node["type"].as_str().unwrap_or_default()
}

fn can_differ(text: &str, is_reversed: bool) -> bool {
    // Those before are letters of other languages, as most are.
    is_reversed || text.contains(|c| c >= '\u{590}')
}

/// Adds what there is in a line to its `text`. The direction of code is its own.
fn read(piece: &mut Value, line: &mut String) {
    match part(piece) {
        Part::Text(text) => line.push_str(text),
        Part::Code => {
            line.push(CODE);
            mark_code(piece, "value");
        }
        Part::Other(character) => line.push(character),
        Part::Nodes => {
            let children = piece["children"].as_array_mut();
            for child in children.into_iter().flatten() {
                read(child, line);
            }
        }
    }
}

enum Part<'a> {
    Text(&'a str),
    Code,
    Other(char),
    Nodes,
}

fn part(piece: &Value) -> Part<'_> {
    let is_filler = || piece.pointer("/data/filler") == Some(&true.into());
    match (kind(piece), piece["value"].as_str()) {
        ("text", _) if is_filler() => Part::Other('\t'),
        ("text", Some(text)) if !is_key(piece) => Part::Text(text),
        ("text" | "inlineCode", _) => Part::Code,
        ("break", _) => Part::Other(BREAK),
        _ if piece["children"].is_array() => Part::Nodes,
        // Those of a header or footer have no type.
        _ => match piece["text"].as_str() {
            Some(text) => Part::Text(text),
            None if piece["page"].is_null() => Part::Other(OTHER),
            None => Part::Other(NUMBER),
        },
    }
}

/// Takes the directions of its characters from `ways`.
fn give(piece: &mut Value, ways: &mut impl Iterator<Item = bool>) {
    match part(piece) {
        Part::Text(text) => {
            if let Some(own) = lengths(text, ways) {
                piece["ways"] = own;
            }
        }
        Part::Code | Part::Other(_) => {
            ways.next();
        }
        Part::Nodes => {
            let children = piece["children"].as_array_mut();
            for child in children.into_iter().flatten() {
                give(child, ways);
            }
        }
    }
}

/// Code runs from left to right wherever it is.
fn mark_code(piece: &mut Value, field: &str) {
    if let Some(ways) = piece[field].as_str().and_then(|text| of(text, false)) {
        piece["ways"] = ways;
    }
}

fn lengths(text: &str, ways: &mut impl Iterator<Item = bool>) -> Option<Value> {
    let mut lengths = vec![0];
    for (character, is_backwards) in text.chars().zip(ways) {
        if is_backwards == lengths.len().is_multiple_of(2) {
            *lengths.last_mut()? += character.len_utf16();
        } else {
            lengths.push(character.len_utf16());
        }
    }
    (lengths.len() > 1).then(|| lengths.into())
}

/// For each character, whether it is in a run from right to left.
fn ways(text: &str, is_reversed: bool) -> Vec<bool> {
    // They are spaces in Word, and would start a paragraph here.
    let text = text.replace(['\n', '\r', '\u{85}', '\u{2029}'], " ");
    let base = if is_reversed {
        Level::rtl()
    } else {
        Level::ltr()
    };
    let info = BidiInfo::new(&text, Some(base));
    let characters: Vec<_> = text
        .char_indices()
        .map(|(at, character)| (bidi_class(character), info.levels[at]))
        .collect();
    let mut all = vec![];
    let kind = |level: Level| (level.is_rtl(), level.number() > 0);
    for part in characters.chunk_by(|(_, one), (_, next)| kind(*one) == kind(*next)) {
        all.extend(part.iter().map(|(_, level)| level.is_rtl()));
        let start = all.len() - part.len();
        // A number runs from left to right inside the other direction, which Word knows. It is in one run with what is
        // around it, or a sign before it could be on its other side.
        let is_inside = part.iter().all(|(_, level)| level.number() > 0);
        let has_letters = part.iter().any(|(class, _)| *class == BidiClass::L);
        let is_between = start > 0 && all.len() < characters.len();
        // Word takes another font for Arabic digits if they are not marked.
        let is_arabic = part.iter().any(|(class, _)| *class == BidiClass::AN);
        if is_inside && !has_letters && (!is_reversed || is_between || is_arabic) {
            all[start..].fill(true);
        }
    }
    all
}

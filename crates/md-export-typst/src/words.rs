//! Finds the words that may be too wide to fit, and the emoji.

use std::collections::{BTreeMap, BTreeSet};

use icu_segmenter::{LineSegmenter, options::LineBreakOptions};
use md_export_text::fonts::EMOJI;
use serde_json::{Map, Value, json};
use typst::syntax::is_newline;
use unicode_segmentation::UnicodeSegmentation;

use crate::code::expand_tabs;

/// In bytes. Shorter words fit on any line but those of narrow cells.
pub(crate) const LONG_WORD: usize = 8;

/// The font for each character that has one of its own, see `Choice::whole`.
pub(crate) type Whole = BTreeMap<String, String>;

/// Finds the text that may be too wide to fit. Each paragraph, heading, cell, line of code and title gets its `text`, and
/// each piece of a text in several gets the byte it starts `from` there, so that the template can also break words that are
/// in several styles. Bytes count from 1.
pub(crate) fn place_text(view: &mut Value, fonts: &Whole) {
    let shortest = match view["type"].as_str() {
        Some("paragraph" | "heading") => LONG_WORD,
        Some("tableCell") => 2,
        Some("code") => return place_lines(view, fonts),
        _ => {
            if let Some(title) = view.pointer("/attributes/title").and_then(Value::as_str) {
                view["title"] = placed(title, LONG_WORD, fonts);
            }
            if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
                for child in children {
                    place_text(child, fonts);
                }
            }
            return;
        }
    };
    let mut whole = String::new();
    place_pieces(view, &mut whole, fonts, false);
    view["text"] = placed(&whole, shortest, fonts);
}

/// Whether any of it has a size of its own, as few documents do.
pub(crate) fn has_sizes(view: &Value) -> bool {
    let children = view["children"].as_array().into_iter().flatten();
    !view["data"]["look"]["size"].is_null() || children.into_iter().any(has_sizes)
}

/// The text with the start and end of each part of at least `shortest` bytes that a line cannot break, by Typst's rules.
pub(crate) fn placed(whole: &str, shortest: usize, fonts: &Whole) -> Value {
    let words = unbroken(whole).filter(|(_, word)| word.len() >= shortest);
    let words: Vec<_> = words
        .map(|(start, word)| [start + 1, start + word.len() + 1])
        .collect();
    json!({ "whole": whole, "words": words, "pieces": apart(whole, 1, fonts) })
}

/// What a line cannot break, by Typst's rules, and where it starts.
pub(crate) fn unbroken(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut start = 0;
    let segmenter = LineSegmenter::new_auto(LineBreakOptions::default());
    let ends: Vec<_> = segmenter.segment_str(text).skip(1).collect();
    ends.into_iter().map(move |end| {
        let word = (start, text[start..end].trim_end());
        start = end;
        word
    })
}

/// Marks the keys whose text is in more than one font. `place_of` says where the font for a character is among those to try.
pub(crate) fn place_keys(view: &mut Value, place_of: &impl Fn(char) -> usize) {
    if is_key(view) {
        let text = view["value"].as_str().unwrap_or_default();
        // All of a cluster is in the font that has its rarest character.
        let fonts = text.graphemes(true).filter_map(|cluster| {
            let drawn = cluster
                .chars()
                .filter(|one| ![AS_EMOJI, JOINER].contains(one));
            drawn.map(place_of).max()
        });
        let fonts: BTreeSet<_> = fonts.collect();
        view["is_mixed"] = (fonts.len() > 1).into();
    }
    let children = view.get_mut("children").and_then(Value::as_array_mut);
    for child in children.into_iter().flatten() {
        place_keys(child, place_of);
    }
}

/// By the text of the line, as Typst draws it.
fn place_lines(view: &mut Value, fonts: &Whole) {
    let code = view["value"].as_str().unwrap_or_default();
    let mut lines = Map::new();
    for line in code.split(is_newline) {
        let line = expand_tabs(line).map(|(_, text)| text).collect::<String>();
        if line.len() >= LONG_WORD {
            let text = placed(&line, LONG_WORD, fonts);
            lines.insert(line, text);
        }
    }
    view["lines"] = lines.into();
}

fn place_pieces(view: &mut Value, whole: &mut String, fonts: &Whole, is_italic: bool) {
    let is_italic = is_italic != (view["type"] == "emphasis");
    match view["type"].as_str() {
        Some("text" | "inlineCode") => {
            // Typst would draw tabs as several characters.
            let text = view["value"].as_str().unwrap_or_default();
            let text = text.replace(['\n', '\t'], " ");
            view["from"] = (whole.len() + 1).into();
            // A key has a line around each of its pieces, so it is one if it can be, and code has its own font for all.
            let is_text = view["type"] == "text" && !is_key(view);
            if has_any(&text, fonts) || is_text && text.contains(AS_EMOJI) {
                view["pieces"] = apart(&text, whole.len() + 1, fonts);
                view["is_italic"] = is_italic.into();
            }
            whole.push_str(&text);
            view["value"] = text.into();
        }
        Some("break" | "image") => whole.push(' '),
        _ => {}
    }
    if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            place_pieces(child, whole, fonts, is_italic);
        }
    }
}

pub(crate) fn is_key(view: &Value) -> bool {
    let styles = view.pointer("/data/style").and_then(Value::as_array);
    styles.is_some_and(|styles| styles.iter().any(|style| style == "kbd"))
}

/// Asks for the character before it as an emoji, where many fonts have a black one too, such as for ❤.
pub(crate) const AS_EMOJI: char = '\u{fe0f}';
pub(crate) const JOINER: char = '\u{200d}';

fn has_any(text: &str, fonts: &Whole) -> bool {
    fonts.keys().any(|character| text.contains(character))
}

fn font_of<'a>(cluster: &str, fonts: &'a Whole) -> Option<&'a str> {
    let own = fonts.get(cluster).map(String::as_str);
    if cluster.contains(AS_EMOJI) {
        Some(EMOJI)
    } else {
        own
    }
}

/// The text in pieces, each with its place and the font that it needs, if it is not that of the text. Such emoji need one.
pub(crate) fn apart(text: &str, start: usize, fonts: &Whole) -> Value {
    if !text.contains(AS_EMOJI) && !has_any(text, fonts) {
        return json!([[start, text, null]]);
    }
    let clusters: Vec<_> = text
        .grapheme_indices(true)
        .map(|(at, cluster)| (at, cluster, font_of(cluster, fonts)))
        .collect();
    let pieces = clusters.chunk_by(|(.., one), (.., next)| one == next);
    let pieces = pieces.map(|piece| {
        let (at, _, font) = piece[0];
        let text: String = piece.iter().map(|(_, cluster, _)| *cluster).collect();
        json!([start + at, text, font])
    });
    pieces.collect()
}

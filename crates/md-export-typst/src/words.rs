//! Finds the words that may be too wide to fit, and the emoji.

use icu_segmenter::{LineSegmenter, options::LineBreakOptions};
use serde_json::{Map, Value, json};
use typst::syntax::is_newline;
use unicode_segmentation::UnicodeSegmentation;

/// The same as in `template/page.typ`.
const TAB_SIZE: usize = 4;
const SPACES: &str = "    ";
/// In bytes. Shorter words fit on any line but those of narrow cells.
pub(crate) const LONG_WORD: usize = 8;

/// Finds the text that may be too wide to fit. Each paragraph, heading, cell, line of code and title gets its `text`, and
/// each piece of a text in several gets the byte it starts `from` there, so that the template can also break words that are
/// in several styles. Bytes count from 1.
pub(crate) fn place_text(view: &mut Value) {
    let shortest = match view["type"].as_str() {
        Some("paragraph" | "heading") => LONG_WORD,
        Some("tableCell") => 2,
        Some("code") => return place_lines(view),
        _ => {
            if let Some(title) = view.pointer("/attributes/title").and_then(Value::as_str) {
                view["title"] = placed(title, LONG_WORD);
            }
            if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
                children.iter_mut().for_each(place_text);
            }
            return;
        }
    };
    let mut whole = String::new();
    place_pieces(view, &mut whole);
    view["text"] = placed(&whole, shortest);
}

/// Whether any of it has a size of its own, as few documents do.
pub(crate) fn has_sizes(view: &Value) -> bool {
    let children = view["children"].as_array().into_iter().flatten();
    !view["data"]["look"]["size"].is_null() || children.into_iter().any(has_sizes)
}

/// The text with the start and end of each part of at least `shortest` bytes that a line cannot break, by Typst's rules.
pub(crate) fn placed(whole: &str, shortest: usize) -> Value {
    let mut words = vec![];
    let mut start = 0;
    let segmenter = LineSegmenter::new_auto(LineBreakOptions::default());
    for end in segmenter.segment_str(whole).skip(1) {
        let length = whole[start..end].trim_end().len();
        if length >= shortest {
            words.push([start + 1, start + length + 1]);
        }
        start = end;
    }
    json!({ "whole": whole, "words": words, "pieces": apart(whole, 1) })
}

/// By the text of the line, as Typst draws it.
fn place_lines(view: &mut Value) {
    let code = view["value"].as_str().unwrap_or_default();
    let mut lines = Map::new();
    for line in code.split(is_newline) {
        let line = expand_tabs(line);
        if line.len() >= LONG_WORD {
            let text = placed(&line, LONG_WORD);
            lines.insert(line, text);
        }
    }
    view["lines"] = lines.into();
}

/// As Typst does.
pub(crate) fn expand_tabs(line: &str) -> String {
    let mut expanded = String::new();
    let mut column = 0;
    for character in line.graphemes(true) {
        let width = if character == "\t" {
            TAB_SIZE - column % TAB_SIZE
        } else {
            1
        };
        expanded.push_str(if character == "\t" {
            &SPACES[..width]
        } else {
            character
        });
        column += width;
    }
    expanded
}

fn place_pieces(view: &mut Value, whole: &mut String) {
    match view["type"].as_str() {
        Some("text" | "inlineCode") => {
            // Typst would draw tabs as several characters.
            let text = view["value"].as_str().unwrap_or_default();
            let text = text.replace(['\n', '\t'], " ");
            view["from"] = (whole.len() + 1).into();
            if view["type"] == "text" && text.contains(AS_EMOJI) {
                view["pieces"] = apart(&text, whole.len() + 1);
            }
            whole.push_str(&text);
            view["value"] = text.into();
        }
        Some("break" | "image") => whole.push(' '),
        _ => {}
    }
    if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            place_pieces(child, whole);
        }
    }
}

/// Asks for the character before it as an emoji, where many fonts have a black one too, such as for ❤.
pub(crate) const AS_EMOJI: char = '\u{fe0f}';
pub(crate) const JOINER: char = '\u{200d}';

/// The text in pieces, each with its place and whether it is of such emoji, which the font for text must not draw.
pub(crate) fn apart(text: &str, start: usize) -> Value {
    if !text.contains(AS_EMOJI) {
        return json!([[start, text, false]]);
    }
    let clusters: Vec<_> = text
        .grapheme_indices(true)
        .map(|(at, cluster)| (at, cluster, cluster.contains(AS_EMOJI)))
        .collect();
    let pieces = clusters.chunk_by(|(.., one), (.., next)| one == next);
    let pieces = pieces.map(|piece| {
        let (at, _, is_emoji) = piece[0];
        let text: String = piece.iter().map(|(_, cluster, _)| *cluster).collect();
        json!([start + at, text, is_emoji])
    });
    pieces.collect()
}

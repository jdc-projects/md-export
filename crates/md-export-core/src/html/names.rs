//! What becomes of each element.

use html5ever::tokenizer::states::RawKind;

const IN_LINE: [&str; 23] = [
    "a", "b", "strong", "i", "em", "cite", "dfn", "var", "s", "strike", "del", "code", "tt",
    "samp", "span", "br", "img", "picture", "source", "sub", "sup", "kbd", "mark",
];
/// Those that say something of the text, but do not change how it looks.
const PLAIN: [&str; 2] = ["wbr", "time"];
const BLOCKS: [&str; 28] = [
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "blockquote",
    "ul",
    "ol",
    "menu",
    "dir",
    "li",
    "pre",
    "table",
    "figure",
    "figcaption",
    "section",
    "article",
    "aside",
    "header",
    "footer",
    "main",
    "nav",
    "details",
    "summary",
];
const PARTS_OF_TABLES: [&str; 9] = [
    "caption", "colgroup", "col", "thead", "tbody", "tfoot", "tr", "td", "th",
];
/// Those that a browser draws in some way that is lost.
const OTHER_BLOCKS: [&str; 10] = [
    "address", "center", "dd", "dialog", "dl", "dt", "fieldset", "hgroup", "legend", "search",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// It has a place in the tree, or looks no different from its words.
    Known,
    /// Its words stay, in blocks of their own.
    Block,
    /// Its words stay, in their line.
    Other,
    /// It goes with all that is in it, which is not for reading.
    Hidden(RawKind),
}

pub(super) fn role(name: &str) -> Role {
    let known = [&IN_LINE[..], &PLAIN, &BLOCKS, &PARTS_OF_TABLES];
    match name {
        "script" => Role::Hidden(RawKind::ScriptData),
        "style" | "iframe" | "noembed" | "noframes" | "template" => Role::Hidden(RawKind::Rawtext),
        _ if known.iter().any(|names| names.contains(&name)) => Role::Known,
        _ if OTHER_BLOCKS.contains(&name) => Role::Block,
        _ => Role::Other,
    }
}

/// Whether it starts a new line.
pub(super) fn is_block(name: &str) -> bool {
    BLOCKS.contains(&name) || OTHER_BLOCKS.contains(&name)
}

//! Finds the pieces of code that differ in colour, for every format, with the syntaxes that Typst has. Preparing that of a
//! language takes far longer than most code, so all documents of a run share them.

use std::{str::FromStr, sync::LazyLock};

use md_export_contract::{CodePiece, Colour, Kind, Manifest, Node, Part, Tone};
use syntect::{
    easy::HighlightLines,
    highlighting::{
        Color, FontStyle, Highlighter, ScopeSelectors, Style, StyleModifier, Theme, ThemeItem,
    },
    parsing::{Scope, SyntaxSet},
};
use tracing::info_span;
use typst_syntax::{LinkedNode, SyntaxNode, highlight, parse, parse_code, parse_math};

use crate::with_stack;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_no_newlines);

struct Rule {
    scopes: &'static str,
    light: &'static str,
    dark: &'static str,
}

const fn rule(scopes: &'static str, light: &'static str, dark: &'static str) -> Rule {
    Rule {
        scopes,
        light,
        dark,
    }
}

/// The dark ones are GitHub's. The light ones are Typst's, but dark enough to read on the background of any design.
const RULES: [Rule; 17] = [
    rule("comment", "#6a6a72", "#9198a1"),
    rule("markup.raw", "#6b6b6f", "#9198a1"),
    rule("constant.character.escape", "#1d6c76", "#79c0ff"),
    rule("punctuation.definition.math", "#157009", "#a5d6ff"),
    rule("punctuation.definition.list", "#8b41b1", "#d2a8ff"),
    rule(
        "entity.name.label, markup.other.reference",
        "#1d6c76",
        "#79c0ff",
    ),
    rule(
        "keyword, constant.language, variable.language",
        "#c12b3a",
        "#ff7b72",
    ),
    rule("storage.type, storage.modifier", "#c12b3a", "#ff7b72"),
    rule("constant", "#b60157", "#79c0ff"),
    rule("string", "#157009", "#a5d6ff"),
    rule(
        "entity.name, variable.function, support",
        "#4560b8",
        "#d2a8ff",
    ),
    rule("support.macro", "#146781", "#79c0ff"),
    rule("meta.annotation", "#301414", "#d2a8ff"),
    rule(
        "entity.other, meta.interpolation, meta.diff.range",
        "#8b41b1",
        "#d2a8ff",
    ),
    rule(
        "markup.inserted, meta.diff.header.to-file",
        "#157009",
        "#7ee787",
    ),
    rule(
        "markup.deleted, meta.diff.header.from-file",
        "#c12b3a",
        "#ffa198",
    ),
    rule(
        "meta.mapping.key.json string.quoted.double.json",
        "#4560b8",
        "#7ee787",
    ),
];

const STYLES: [(&str, FontStyle); 3] = [
    (
        "markup.bold, markup.heading, entity.name.section, markup.list.term",
        FontStyle::BOLD,
    ),
    ("markup.italic", FontStyle::ITALIC),
    ("markup.underline", FontStyle::UNDERLINE),
];

/// Its colours are not colours: `r` counts the rules from 1, and 0 is ordinary text.
static THEME: LazyLock<Theme> = LazyLock::new(|| {
    let item = |scopes, style| ThemeItem {
        scope: ScopeSelectors::from_str(scopes).expect("the scopes are valid"),
        style,
    };
    let colours = (1..).zip(&RULES).map(|(number, rule)| {
        let foreground = Some(Color {
            r: number,
            ..Color::BLACK
        });
        item(
            rule.scopes,
            StyleModifier {
                foreground,
                ..StyleModifier::default()
            },
        )
    });
    let styles = STYLES.map(|(scopes, style)| {
        item(
            scopes,
            StyleModifier {
                font_style: Some(style),
                ..StyleModifier::default()
            },
        )
    });
    Theme {
        scopes: colours.chain(styles).collect(),
        ..Theme::default()
    }
});

/// Every colour that the pieces can have, in the order that they count them.
fn colours() -> Vec<Colour> {
    let tone = |colour: &str| Tone::try_from(colour.to_owned()).expect("each is a colour");
    let both = |rule: &Rule| Colour::Two {
        light: tone(rule.light),
        dark: tone(rule.dark),
    };
    RULES.iter().map(both).collect()
}

/// Gives each block of code its lines if the renderer draws those, instead of any that a plugin made up, and returns the
/// colours that they are in, if there are any.
pub(crate) fn colour(root: &mut Node, manifest: &Manifest) -> Vec<Colour> {
    // The syntaxes stay. In a thread of their own they do not lie behind the document, whose memory could not go back to the system
    // then on Linux.
    let is_any = with_stack(&info_span!("code"), || {
        colour_in(root, manifest.is_drawing(Part::Code))
    });
    if is_any { colours() } else { vec![] }
}

/// Whether there was any.
fn colour_in(node: &mut Node, is_drawn: bool) -> bool {
    if let Kind::Code { value, lang, .. } = &mut node.kind {
        if value.contains("\r\n") {
            *value = value.replace("\r\n", "\n"); // from a character reference or a plugin
        }
        let lang = lang.as_deref().filter(|_| is_drawn);
        let lines = lang.and_then(|lang| lines_of(value, lang));
        let is_known = lines.is_some();
        if is_known || node.data.is_some() {
            node.data.get_or_insert_default().lines = lines;
        }
        return is_known;
    }
    let mut is_any = false;
    for child in node.children_mut().into_iter().flatten() {
        is_any |= colour_in(child, is_drawn);
    }
    is_any
}

/// Nothing unless the language is known.
fn lines_of(code: &str, language: &str) -> Option<Vec<Vec<CodePiece>>> {
    // Only the plugin for it needs to know that it is not just any JSON.
    let is_chart = language.eq_ignore_ascii_case("vega-lite");
    let language = if is_chart { "json" } else { language };
    if let Some(lines) = typst_lines(code, language) {
        return Some(lines);
    }
    let syntax = SYNTAXES.find_syntax_by_token(language)?;
    let mut lines = HighlightLines::new(syntax, &THEME);
    let lines = code
        .split('\n')
        .map(|line| Some(pieces(&lines.highlight_line(line, &SYNTAXES).ok()?)));
    lines.collect()
}

/// In a tree of Typst, whose parser allows less, but for a long chain of operators or fields. Working out the colours of one
/// takes time that grows with its square.
const DEEPEST: usize = 500;

fn depth_of(root: &SyntaxNode) -> usize {
    let mut deepest = 0;
    let mut nodes = vec![(root, 1)];
    while let Some((node, depth)) = nodes.pop() {
        deepest = deepest.max(depth);
        nodes.extend(node.children().map(|child| (child, depth + 1)));
    }
    deepest
}

/// Those of Typst, which has no such syntax but a parser.
fn typst_lines(code: &str, language: &str) -> Option<Vec<Vec<CodePiece>>> {
    let root = match &*language.to_ascii_lowercase() {
        "typ" | "typst" => parse(code),
        "typc" => parse_code(code),
        "typm" => parse_math(code),
        _ => return None,
    };
    if depth_of(&root) > DEEPEST {
        return None;
    }
    let mut lines = vec![vec![]];
    let highlighter = Highlighter::new(&THEME);
    add_typst(&LinkedNode::new(&root), &[], &highlighter, &mut lines);
    Some(lines.iter().map(|parts| pieces(parts)).collect())
}

/// All in a node, which has these scopes, to the last of the lines and new ones.
fn add_typst<'a>(
    node: &LinkedNode<'a>,
    scopes: &[Scope],
    highlighter: &Highlighter<'_>,
    lines: &mut Vec<Vec<(Style, &'a str)>>,
) {
    let mut scopes = scopes.to_vec();
    let scope = highlight(node).and_then(|tag| Scope::new(tag.tm_scope()).ok());
    scopes.extend(scope);
    if node.children().len() > 0 {
        for child in node.children() {
            add_typst(&child, &scopes, highlighter, lines);
        }
        return;
    }
    let style = highlighter.style_for_stack(&scopes);
    for (index, text) in node.get().leaf_text().as_str().split('\n').enumerate() {
        if index > 0 {
            lines.push(vec![]);
        }
        if let Some(line) = lines.last_mut().filter(|_| !text.is_empty()) {
            line.push((style, text));
        }
    }
}

fn pieces(parts: &[(Style, &str)]) -> Vec<CodePiece> {
    let same = parts.chunk_by(|(style, _), (next, _)| is_same(*style, *next));
    same.map(|parts| {
        let Style {
            foreground,
            font_style,
            ..
        } = parts[0].0;
        CodePiece {
            text: parts.iter().map(|(_, text)| *text).collect(),
            colour: usize::from(foreground.r).checked_sub(1),
            bold: font_style.contains(FontStyle::BOLD),
            italic: font_style.contains(FontStyle::ITALIC),
            underline: font_style.contains(FontStyle::UNDERLINE),
        }
    })
    .collect()
}

fn is_same(style: Style, next: Style) -> bool {
    (style.foreground.r, style.font_style) == (next.foreground.r, next.font_style)
}

#[cfg(test)]
pub(crate) fn inks(is_dark: bool) -> impl Iterator<Item = &'static str> {
    let ink = move |rule: &'static Rule| if is_dark { rule.dark } else { rule.light };
    RULES.iter().map(ink)
}

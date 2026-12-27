//! Highlights code with the syntaxes and the light colours that Typst has, so that it looks as in a PDF.

use std::{fmt::Write, str::FromStr, sync::LazyLock};

use syntect::{
    easy::HighlightLines,
    highlighting::{Color, FontStyle, ScopeSelectors, Style, StyleModifier, Theme, ThemeItem},
    parsing::SyntaxSet,
};

use crate::write::escape;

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

/// The dark ones are GitHub's, as in a PDF. The light ones are Typst's.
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

/// The value of each colour, for the classes that `highlight` uses.
pub(crate) fn colours(is_dark: bool) -> String {
    let mut css = String::new();
    for (number, rule) in (1..).zip(&RULES) {
        let colour = if is_dark { rule.dark } else { rule.light };
        let _ = write!(css, "--c{number}:{colour};");
    }
    css
}

pub(crate) fn classes() -> String {
    let mut css = String::new();
    for number in 1..=RULES.len() {
        let _ = write!(css, ".c{number}{{color:var(--c{number})}}");
    }
    css
}

/// The code in HTML, with its colours if the language is known.
pub(crate) fn highlight(code: &str, language: Option<&str>) -> String {
    let syntax = language.and_then(|language| SYNTAXES.find_syntax_by_token(language));
    let Some(syntax) = syntax else {
        return escape(code);
    };
    let mut lines = HighlightLines::new(syntax, &THEME);
    let mut html = String::new();
    for (index, line) in code.split('\n').enumerate() {
        if index > 0 {
            html.push('\n');
        }
        let Ok(pieces) = lines.highlight_line(line, &SYNTAXES) else {
            return escape(code);
        };
        let same = pieces.chunk_by(|(style, _), (next, _)| class(*style) == class(*next));
        for pieces in same {
            let text: String = pieces.iter().map(|(_, piece)| *piece).collect();
            html.push_str(&span(&class(pieces[0].0), &text));
        }
    }
    html
}

fn span(class: &str, text: &str) -> String {
    let text = escape(text);
    if class.is_empty() {
        text
    } else {
        format!("<span class=\"{class}\">{text}</span>")
    }
}

fn class(style: Style) -> String {
    let mut classes = vec![];
    if style.foreground.r > 0 {
        classes.push(format!("c{}", style.foreground.r));
    }
    let fonts = [
        (FontStyle::BOLD, "bold"),
        (FontStyle::ITALIC, "italic"),
        (FontStyle::UNDERLINE, "underline"),
    ];
    let fonts = fonts
        .iter()
        .filter(|(font, _)| style.font_style.contains(*font));
    classes.extend(fonts.map(|(_, class)| (*class).into()));
    classes.join(" ")
}

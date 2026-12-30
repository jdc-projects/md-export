//! Highlights code with the syntaxes that Typst has, and has the colours for every format.

use std::{str::FromStr, sync::LazyLock};

use syntect::{
    easy::HighlightLines,
    highlighting::{Color, FontStyle, ScopeSelectors, Style, StyleModifier, Theme, ThemeItem},
    parsing::SyntaxSet,
};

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

/// Text in one colour and style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub look: Look,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Where the colour is in `colours`, or none for that of ordinary text.
    pub colour: Option<usize>,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_underlined: bool,
}

impl From<Style> for Look {
    fn from(style: Style) -> Self {
        Self {
            colour: usize::from(style.foreground.r).checked_sub(1),
            is_bold: style.font_style.contains(FontStyle::BOLD),
            is_italic: style.font_style.contains(FontStyle::ITALIC),
            is_underlined: style.font_style.contains(FontStyle::UNDERLINE),
        }
    }
}

/// Every colour that highlighted code can have, such as `#6a6a72`.
pub fn colours(is_dark: bool) -> impl ExactSizeIterator<Item = &'static str> {
    RULES
        .iter()
        .map(move |rule| if is_dark { rule.dark } else { rule.light })
}

/// The same colours and styles as a theme in the only form that Typst takes. Ordinary text has none, and so that around it.
#[must_use]
pub fn theme(is_dark: bool) -> String {
    let rule = |scopes: &str, key: &str, value: &str| {
        format!(
            "<dict><key>scope</key><string>{scopes}</string><key>settings</key>\
             <dict><key>{key}</key><string>{value}</string></dict></dict>"
        )
    };
    let colours = RULES.iter().zip(colours(is_dark));
    let colours = colours.map(|(it, colour)| rule(it.scopes, "foreground", colour));
    let styles = STYLES.iter().map(|(scopes, style)| {
        let name = match *style {
            FontStyle::BOLD => "bold",
            FontStyle::ITALIC => "italic",
            _ => "underline",
        };
        rule(scopes, "fontStyle", name)
    });
    let rules: String = colours.chain(styles).collect();
    // The first is not a rule but what holds for all, which is nothing.
    let general = "<dict><key>settings</key><dict></dict></dict>";
    format!(
        "<plist version=\"1.0\"><dict><key>settings</key><array>{general}{rules}</array></dict></plist>"
    )
}

/// The pieces of each line, which are plain unless the language is known.
#[must_use]
pub fn highlight(code: &str, language: Option<&str>) -> Vec<Vec<Piece>> {
    // Only the plugin for it needs to know that it is not just any JSON.
    let is_chart = |name: &&str| name.eq_ignore_ascii_case("vega-lite");
    let language = language.map(|name| if is_chart(&name) { "json" } else { name });
    let syntax = language.and_then(|language| SYNTAXES.find_syntax_by_token(language));
    let mut lines = syntax.map(|syntax| HighlightLines::new(syntax, &THEME));
    let coloured = code.split('\n').map(|line| match &mut lines {
        Some(lines) => Some(pieces(&lines.highlight_line(line, &SYNTAXES).ok()?)),
        None => Some(plain(line)),
    });
    let coloured: Option<_> = coloured.collect();
    coloured.unwrap_or_else(|| code.split('\n').map(plain).collect())
}

fn pieces(parts: &[(Style, &str)]) -> Vec<Piece> {
    let same = parts.chunk_by(|(style, _), (next, _)| Look::from(*style) == Look::from(*next));
    same.map(|parts| Piece {
        text: parts.iter().map(|(_, text)| *text).collect(),
        look: parts[0].0.into(),
    })
    .collect()
}

fn plain(line: &str) -> Vec<Piece> {
    vec![Piece {
        text: line.into(),
        look: Look::default(),
    }]
}

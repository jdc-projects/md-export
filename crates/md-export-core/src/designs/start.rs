//! Writes the `design.yaml` that somebody starts their own design from.

use std::fmt::Write;

use md_export_contract::DESIGN;
use serde_json::Value;

use crate::config::Table;

/// Where editors find what a `design.yaml` can have.
const SCHEMA: &str = concat!(
    "https://raw.githubusercontent.com/jdc-projects/md-export/v",
    env!("CARGO_PKG_VERSION"),
    "/crates/md-export-contract/schemas/1/design.json"
);
const EXAMPLE: &str = "For example:";
/// More characters than this go on lines of their own.
const LONGEST: usize = 100;

/// Each setting with what it is for, and a value for when the design it starts from has none.
const SETTINGS: [(&str, &str, &str); 29] = [
    (
        "primary",
        "Titles, headings and the headers of tables, and what has no colour of its own below. A colour is \"#rrggbb\", the name of another, or { light: …, dark: … }",
        "\"#4f46e5\"",
    ),
    (
        "secondary",
        "Notes and quotes. Without it, primary",
        "primary",
    ),
    (
        "accent",
        "Links. Without it, secondary or else primary",
        "primary",
    ),
    (
        "text",
        "The text",
        "{ light: \"#1f2328\", dark: \"#e6edf3\" }",
    ),
    (
        "charts",
        "For diagrams and charts, for things that differ. More are added if there are too few",
        "[primary]",
    ),
    (
        "fonts",
        "Fonts from Google Fonts, for the next three. `md-export install` gets them",
        "[Inter]",
    ),
    ("heading_font", "The font of headings", "Arimo"),
    ("body_font", "The font of text", "Arimo"),
    ("code_font", "The font of code", "DejaVu Sans Mono"),
    ("corners", "Of boxes and code: square or round", "square"),
    ("align", "Lines of text: left or justified", "left"),
    (
        "spacing",
        "Between lines, paragraphs and headings: tight, normal or roomy",
        "normal",
    ),
    ("table_style", "minimal, lines, striped or grid", "lines"),
    ("numbered_headings", "Numbers such as 1.2", "false"),
    (
        "logo",
        "A picture in this folder",
        "{ file: logo.svg, alt: Acme, height: 9mm }",
    ),
    (
        "header",
        "The top of each page. Has {title}, {subtitle}, {authors}, {date}, {page}, {pages} and {logo}",
        "{ left: \"{logo}\" }",
    ),
    (
        "footer",
        "The bottom of each page",
        "{ right: \"{page} / {pages}\" }",
    ),
    (
        "cover",
        "A first page with the title, authors, date and logo",
        "false",
    ),
    (
        "above_title",
        "A line above the title, on the same block of colour if it has one",
        "{ right: \"{authors}\" }",
    ),
    (
        "colours",
        "The other colours: quiet for small text, line for lines, soft for backgrounds",
        "{ quiet: \"#59636e\" }",
    ),
    ("page", "The paper and its margins", "{ margin: 20mm }"),
    (
        "body",
        "Its size and lines",
        "{ size: 11pt, line_height: 1.35 }",
    ),
    (
        "headings",
        "By level. Sizes are multiples of that of text",
        "{ 1: { colour: primary } }",
    ),
    (
        "subtitle",
        "The line below the title, if the document has a subtitle",
        "{ size: 1.25, colour: quiet }",
    ),
    (
        "tables",
        "Lines are all, rows, ends or none",
        "{ lines: rows, line: { width: 0.75pt, colour: line } }",
    ),
    (
        "boxes",
        "Notes, tips and other callouts",
        "{ colour: secondary, tint: true }",
    ),
    ("quotes", "Quotes", "{ colour: secondary-dark }"),
    ("code", "Blocks of code", "{ fill: soft }"),
    (
        "captions",
        "Of pictures, code and tables. Those with pictures are at the start or in the center",
        "{ colour: quiet, align: center }",
    ),
];

/// The text of a design that extends the one called `base` as `extends`. The base's own `settings` are there as comments.
pub(super) fn text(base: &str, extends: &str, settings: &Table) -> String {
    let mut text = format!(
        "# yaml-language-server: $schema={SCHEMA}\n\
         # A design of your own, which looks like {base} until you change it. To do that, take away the \"#\" before a setting.\n\
         # Each has the value of {base}, or an example if that does not set it.\n\
         version: {DESIGN}\nextends: {}\n",
        written(&Value::from(extends)),
    );
    for (name, purpose, example) in SETTINGS {
        let _ = writeln!(text, "\n# {purpose}");
        let lines = match settings.get(name) {
            Some(Value::Object(_)) if name == "logo" => {
                // It is in the folder of that design, and not of this one.
                let _ = writeln!(text, "# {base} has one, which this has too. {EXAMPLE}");
                format!("{name}: logo.svg")
            }
            Some(own) => setting(name, own),
            None => {
                let _ = writeln!(text, "# {EXAMPLE}");
                format!("{name}: {example}")
            }
        };
        for line in lines.lines() {
            let _ = writeln!(text, "#{line}");
        }
    }
    text += "\n# What a config that uses this design may change, if not all that it could in the one above\n";
    let _ = writeln!(text, "# {EXAMPLE}\n#options: [primary, secondary, logo]");
    text
}

/// On one line, or on one for each part if that would be long.
fn setting(name: &str, value: &Value) -> String {
    let line = format!("{name}: {}", written(value));
    match value {
        Value::Object(parts) if line.len() > LONGEST => {
            let parts = parts.iter().map(|part| format!("\n  {}", entry(part)));
            format!("{name}:{}", parts.collect::<String>())
        }
        _ => line,
    }
}

fn entry((name, value): (&String, &Value)) -> String {
    format!("{name}: {}", written(value))
}

/// As people write it.
fn written(value: &Value) -> String {
    let list = |parts: Vec<String>| parts.join(", ");
    match value {
        Value::Object(parts) => format!("{{ {} }}", list(parts.iter().map(entry).collect())),
        Value::Array(parts) => format!("[{}]", list(parts.iter().map(written).collect())),
        Value::String(text) if is_plain(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Whether YAML reads it as text without quotes.
fn is_plain(text: &str) -> bool {
    let is_word = |word: &str| {
        let mut characters = word.chars();
        let is_first = characters.next().is_some_and(|it| it.is_ascii_alphabetic());
        is_first && characters.all(|it| it.is_ascii_alphanumeric() || "-_.".contains(it))
    };
    let is_length = |text: &str| {
        let digits = text.trim_end_matches(|it: char| it.is_ascii_alphabetic());
        digits.len() < text.len() && digits.parse::<f64>().is_ok() && !text.contains(['e', 'x'])
    };
    let has_meaning = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"];
    is_length(text)
        || text.split(' ').all(is_word) && !has_meaning.contains(&text.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn explains_every_setting() {
        let schema = include_str!("../../../md-export-contract/schemas/1/design.json");
        let schema: Value = serde_json::from_str(schema).unwrap();
        let known = schema["properties"].as_object().unwrap().keys();
        let known: BTreeSet<_> = known.map(String::as_str).collect();
        let ours = SETTINGS.iter().map(|(name, ..)| *name);
        let ours: BTreeSet<_> = ours.chain(["version", "extends", "options"]).collect();
        assert_eq!(ours, known);
    }

    #[test]
    fn has_quotes_only_where_yaml_needs_them() {
        for plain in ["Fira Sans", "a.b", "20mm", "primary-dark"] {
            assert_eq!(written(&plain.into()), plain);
        }
        for odd in [
            "#0969da", "{title}", "no", "2e3", "0x1f", "12", "a: b", "-a", "a  b", "",
        ] {
            assert_eq!(written(&odd.into()), format!("{odd:?}"));
        }
    }

    #[test]
    fn what_is_long_has_a_line_for_each_part() {
        let long = |length: usize| serde_json::json!({ "a": "x".repeat(length), "b": "z" });
        let fits = LONGEST - "body: { a: , b: z }".len();
        assert!(!setting("body", &long(fits)).contains('\n'));
        let lines = format!("body:\n  a: {}\n  b: z", "x".repeat(fits + 1));
        assert_eq!(setting("body", &long(fits + 1)), lines);
    }
}

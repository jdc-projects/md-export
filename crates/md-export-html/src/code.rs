//! Highlighted code in HTML.

use std::fmt::Write;

use md_export_render::code::{self, Look};

use crate::write::escape;

/// The value of each colour, for the classes that `highlight` uses.
pub(crate) fn colours(is_dark: bool) -> String {
    let mut css = String::new();
    for (number, colour) in (1..).zip(code::colours(is_dark)) {
        let _ = write!(css, "--c{number}:{colour};");
    }
    css
}

pub(crate) fn classes() -> String {
    let mut css = String::new();
    for number in 1..=code::colours(false).len() {
        let _ = write!(css, ".c{number}{{color:var(--c{number})}}");
    }
    css
}

/// The code in HTML, with its colours if the language is known.
pub(crate) fn highlight(code: &str, language: Option<&str>) -> String {
    let mut html = String::new();
    for (index, line) in code::highlight(code, language).iter().enumerate() {
        if index > 0 {
            html.push('\n');
        }
        for piece in line {
            html.push_str(&span(&class(piece.look), &piece.text));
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

fn class(look: Look) -> String {
    let mut classes = vec![];
    if let Some(colour) = look.colour {
        classes.push(format!("c{}", colour + 1));
    }
    let fonts = [
        (look.is_bold, "bold"),
        (look.is_italic, "italic"),
        (look.is_underlined, "underline"),
    ];
    let fonts = fonts.iter().filter(|(is_on, _)| *is_on);
    classes.extend(fonts.map(|(_, class)| (*class).into()));
    classes.join(" ")
}

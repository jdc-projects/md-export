//! The colours of code in HTML.

use std::fmt::Write;

use md_export_contract::{CodePiece, Colour};

use crate::write::escape;

/// The value of each colour, for the classes that `lines` uses.
pub(crate) fn values(colours: &[Colour], is_dark: bool) -> String {
    let mut css = String::new();
    for (number, colour) in (1..).zip(colours) {
        let tone = if is_dark {
            colour.dark()
        } else {
            colour.light()
        };
        let _ = write!(css, "--c{number}:{};", tone.as_str());
    }
    css
}

pub(crate) fn classes(colours: &[Colour]) -> String {
    let mut css = String::new();
    for number in 1..=colours.len() {
        let _ = write!(css, ".c{number}{{color:var(--c{number})}}");
    }
    css
}

/// The code in HTML, with its colours.
pub(crate) fn lines(lines: &[Vec<CodePiece>]) -> String {
    let mut html = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            html.push('\n');
        }
        for piece in line {
            html.push_str(&span(&class(piece), &piece.text));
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

fn class(piece: &CodePiece) -> String {
    let mut classes = vec![];
    if let Some(colour) = piece.colour {
        classes.push(format!("c{}", colour + 1));
    }
    let fonts = [
        (piece.bold, "bold"),
        (piece.italic, "italic"),
        (piece.underline, "underline"),
    ];
    let fonts = fonts.iter().filter(|(is_on, _)| *is_on);
    classes.extend(fonts.map(|(_, class)| (*class).into()));
    classes.join(" ")
}

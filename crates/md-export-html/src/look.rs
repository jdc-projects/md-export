//! The colours and markers that plugins give, as attributes.

use std::fmt::Write;

use md_export_contract::{Colour, Look, Node, Tone};

/// Around text with a look of its own. One with a background has space beside it, as a badge has.
pub(crate) fn text_style(node: &Node) -> Option<String> {
    let look = node.look()?;
    let mut css = vec![];
    css.extend(look.colour.iter().map(|it| format!("color:{}", colour(it))));
    css.extend(look.size.map(|size| format!("font-size:{size}em")));
    css.extend(
        look.fill
            .iter()
            .map(|it| format!("background:{}", colour(it))),
    );
    let class = look.fill.as_ref().map_or("", |_| " class=\"badge\"");
    (!css.is_empty()).then(|| format!("{class} style=\"{}\"", css.join(";")))
}

/// What stands before a block that starts a page, or has space of its own before it.
pub(crate) fn gap(node: &Node) -> String {
    let page = if node.is_on_new_page() {
        " class=\"new-page\""
    } else {
        ""
    };
    match node.space() {
        None if page.is_empty() => String::new(),
        None => format!("<div{page}></div>\n"),
        Some(space) => format!("<div{page} style=\"height:{space}em\"></div>\n"),
    }
}

/// The class of a box, with its colours unless it is a plain one.
pub(crate) fn box_style(node: &Node) -> String {
    let plain = if node.is_group() {
        " class=\"box group\""
    } else {
        " class=\"box\""
    };
    let plain = String::from(plain);
    let Some(look) = node.look().filter(|look| **look != Look::default()) else {
        return plain;
    };
    let mut css = match &look.accent {
        Some(accent) => format!("--colour:{}", colour(accent)),
        None => String::from("--colour:var(--text)"),
    };
    match (&look.border, &look.accent) {
        (Some(border), Some(_)) => {
            let border = colour(border);
            let _ = write!(
                css,
                ";border-block:1px solid {border};border-inline-end:1px solid {border}"
            );
        }
        (Some(border), None) => {
            let _ = write!(css, ";border:1px solid {}", colour(border));
        }
        (None, Some(_)) => {}
        (None, None) => css.push_str(";border:0"),
    }
    if let Some(fill) = &look.fill {
        let _ = write!(css, ";background:{}", colour(fill));
    } else if look.accent.is_none() {
        css.push_str(";background:none");
    }
    format!("{plain} style=\"{css}\"")
}

/// A property, so that a narrow screen can have one column instead.
pub(crate) fn column_widths(shares: &[f64]) -> String {
    let widths: Vec<_> = shares
        .iter()
        .map(|share| format!("minmax(0,{share}fr)"))
        .collect();
    format!(" style=\"--columns:{}\"", widths.join(" "))
}

/// For what has a marker beside it.
pub(crate) fn marked(marker: &str) -> String {
    match marker.chars().count() {
        0 | 1 => " class=\"marked\"".into(),
        length => format!(" class=\"marked\" style=\"padding-inline-start:{length}em\""),
    }
}

/// What stands beside each item of a list, instead of what a browser would draw.
pub(crate) fn list_marker(node: &Node) -> String {
    match node.marker() {
        None => String::new(),
        // Some browsers would otherwise no longer say that it is a list.
        Some("") => " class=\"unmarked\" role=\"list\"".into(),
        Some(marker) => {
            let room = marker.chars().count();
            format!(
                " style=\"list-style-type:'{} ';padding-inline-start:max(2.5em,{room}em)\"",
                in_css(marker)
            )
        }
    }
}

/// By their numbers, so that no character can end the text or the attribute.
fn in_css(text: &str) -> String {
    let mut css = String::new();
    for character in text.chars() {
        let _ = write!(css, "\\{:x} ", u32::from(character));
    }
    css
}

fn colour(colour: &Colour) -> String {
    match colour {
        Colour::One(tone) => self::tone(tone),
        Colour::Two { light, dark } => format!("light-dark({},{})", tone(light), tone(dark)),
    }
}

fn tone(tone: &Tone) -> String {
    if tone.is_name() {
        format!("var(--{})", tone.as_str())
    } else {
        tone.as_str().into()
    }
}

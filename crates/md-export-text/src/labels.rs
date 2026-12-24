//! Prepares the text of Mermaid's SVGs for Typst.

use quick_xml::{
    Reader, Writer, XmlVersion,
    events::{BytesStart, Event},
};

use crate::lines::{Item, Piece, write_lines};
use crate::{
    fonts::{MONO, SANS, Style},
    resolve,
};

pub struct Labelled {
    pub svg: Vec<u8>,
    /// What the author calls the diagram and says about it, or else its type.
    pub alt: String,
}

/// Whether a CSS `font-family` asks for characters of equal width.
#[must_use]
pub fn is_mono(family: &str) -> bool {
    let family = family.to_ascii_lowercase();
    ["mono", "courier", "consolas", "menlo"]
        .iter()
        .any(|name| family.contains(name))
}

#[must_use]
pub fn main_font(is_mono: bool) -> &'static str {
    if is_mono { MONO } else { SANS }
}

const ROOT_SIZE: f64 = 16.0;

/// A CSS length or font size in pixels, where the text around it is `size`.
fn length(text: &str, size: f64) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    let split = text
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let unit = match unit {
        "" | "px" => 1.0,
        "em" => size,
        "%" => size / 100.0,
        "ex" | "ch" => size / 2.0,
        "rem" => ROOT_SIZE,
        "pt" => 4.0 / 3.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "xx-small" => return Some(9.0),
        "x-small" => return Some(10.0),
        "small" => return Some(13.0),
        "medium" => return Some(ROOT_SIZE),
        "large" => return Some(18.0),
        "x-large" => return Some(24.0),
        "xx-large" => return Some(32.0),
        "smaller" => return Some(size / 1.2),
        "larger" => return Some(size * 1.2),
        _ => return None,
    };
    let pixels = number.trim().parse::<f64>().ok()? * unit;
    (pixels.is_finite() && pixels >= 0.0).then_some(pixels)
}

/// Names a font that has every character for each part of the text.
///
/// # Errors
/// If the SVG cannot be read.
pub fn label(svg: &str) -> Result<Labelled, String> {
    let mut reader = Reader::from_str(svg);
    let mut labeller = Labeller::new(svg.len());
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Text(text) => labeller.text.push_str(&text),
            Event::CData(text) => labeller.text.push_str(&text),
            Event::GeneralRef(entity) => labeller.text.push_str(&resolve(&entity)),
            Event::Start(tag) => {
                labeller.end_text();
                let (tag, element) = labeller.tag(&tag)?;
                labeller.items.push(Item::Tag(Event::Start(tag)));
                labeller.open.push(element);
            }
            Event::Empty(tag) => {
                labeller.end_text();
                let (tag, _) = labeller.tag(&tag)?;
                labeller.items.push(Item::Tag(Event::Empty(tag)));
            }
            Event::End(tag) => {
                labeller.end_text();
                labeller.items.push(Item::Tag(Event::End(tag.into_owned())));
                labeller.open.pop();
                if labeller.current().role != Role::Drawn {
                    write_lines(&mut labeller.writer, &mut labeller.items)?;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let alt = match (labeller.title.trim(), labeller.description.trim()) {
        ("", "") => format!("Diagram ({})", labeller.kind),
        ("", only) | (only, "") => only.into(),
        (title, description) => format!("{title}: {description}"),
    };
    Ok(Labelled {
        svg: labeller.writer.into_inner(),
        alt,
    })
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Role {
    #[default]
    Other,
    Drawn,
    Title,
    Description,
}

/// What an element passes on to the text inside it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Element {
    role: Role,
    pub(crate) is_mono: bool,
    pub(crate) style: Style,
    /// In pixels.
    pub(crate) size: f64,
    pub(crate) spacing: f64,
    /// How much of a line is before its position: none, half or all.
    pub(crate) anchor: f64,
}

struct Labeller {
    writer: Writer<Vec<u8>>,
    /// What is not written yet: at most one `<text>`.
    items: Vec<Item>,
    open: Vec<Element>,
    text: String,
    /// Where the line starts, until its first text.
    start: Option<f64>,
    shift: f64,
    kind: String,
    title: String,
    description: String,
}

impl Labeller {
    fn new(size: usize) -> Self {
        Self {
            writer: Writer::new(Vec::with_capacity(size)),
            items: vec![],
            open: vec![],
            text: String::new(),
            start: None,
            shift: 0.0,
            kind: String::new(),
            title: String::new(),
            description: String::new(),
        }
    }

    fn current(&self) -> Element {
        self.open.last().copied().unwrap_or(Element {
            size: ROOT_SIZE,
            ..Element::default()
        })
    }

    fn tag(&mut self, tag: &BytesStart<'_>) -> Result<(BytesStart<'static>, Element), String> {
        let mut element = self.current();
        if tag.name().as_ref() == "text" {
            element.role = Role::Drawn;
            self.start = Some(0.0);
        }
        let mut spacing = None;
        let mut clean = BytesStart::new(tag.name().as_ref().to_owned());
        for attribute in tag.attributes() {
            let attribute = attribute.map_err(|e| e.to_string())?;
            let mut value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| e.to_string())?;
            let number = || value.trim_end_matches("px").parse::<f64>().ok();
            match attribute.key.as_ref() {
                "x" if element.role == Role::Drawn => self.start = number(),
                "dx" if element.role == Role::Drawn => self.shift += number().unwrap_or_default(),
                "id" if value == "m-title" => element.role = Role::Title,
                "id" if value == "m-desc" => element.role = Role::Description,
                "aria-roledescription" if self.open.is_empty() => {
                    self.kind = value.clone().into_owned();
                }
                "font-size" => {
                    // Given in pixels, so that what is placed is also what is drawn.
                    element.size = length(&value, element.size).unwrap_or(element.size);
                    value = element.size.to_string().into();
                }
                "letter-spacing" => spacing = Some(value.clone().into_owned()),
                "font-weight" => {
                    element.style.bold =
                        value == "bold" || number().is_some_and(|weight| weight >= 600.0);
                }
                "font-style" => element.style.italic = value != "normal",
                "text-anchor" => {
                    element.anchor = match &*value {
                        "middle" => 0.5,
                        "end" => 1.0,
                        _ => 0.0,
                    }
                }
                "font-family" => {
                    element.is_mono = is_mono(&value);
                    value = main_font(element.is_mono).into();
                }
                _ => {}
            }
            clean.push_attribute((attribute.key.as_ref(), &*value));
        }
        if let Some(spacing) = spacing {
            element.spacing = length(&spacing, element.size).unwrap_or_default();
        }
        Ok((clean, element))
    }

    fn end_text(&mut self) {
        let text = std::mem::take(&mut self.text);
        if text.is_empty() {
            return;
        }
        let element = self.current();
        match element.role {
            Role::Title => self.title.push_str(&text),
            Role::Description => self.description.push_str(&text),
            Role::Drawn | Role::Other => {}
        }
        if element.role != Role::Drawn {
            self.items.push(Item::Other(text));
            return;
        }
        self.items.push(Item::Piece(Piece {
            // Line breaks would each start a paragraph.
            text: text.replace(|c: char| c.is_control() || c == '\u{2029}', " "),
            element,
            start: self.start.take(),
            shift: std::mem::take(&mut self.shift),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::length;

    #[test]
    fn lengths_become_pixels() {
        let cases = [
            ("20", 20.0),
            (" 20PX ", 20.0),
            ("1.5em", 15.0),
            ("150%", 15.0),
            ("3ex", 15.0),
            ("3ch", 15.0),
            ("2rem", 32.0),
            ("12pt", 16.0),
            ("2pc", 32.0),
            ("0.5in", 48.0),
            ("2.54cm", 96.0),
            ("25.4mm", 96.0),
            ("xx-small", 9.0),
            ("x-small", 10.0),
            ("small", 13.0),
            ("medium", 16.0),
            ("large", 18.0),
            ("x-large", 24.0),
            ("xx-large", 32.0),
            ("smaller", 10.0 / 1.2),
            ("larger", 12.0),
            ("0", 0.0),
        ];
        for (text, pixels) in cases {
            let actual = length(text, 10.0);
            assert!(
                actual.is_some_and(|actual| (actual - pixels).abs() < 1e-9),
                "{text}: {actual:?}"
            );
        }
        for text in ["", "em", "-1px", "2vw", "1e999px", "inherit"] {
            assert_eq!(length(text, 10.0), None, "{text}");
        }
    }
}

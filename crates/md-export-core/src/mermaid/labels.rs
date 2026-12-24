//! Prepares the text of Mermaid's SVGs for Typst.

use quick_xml::{
    Reader, Writer, XmlVersion,
    events::{BytesStart, Event},
};

use super::lines::{Item, Piece, write_lines};
use crate::{
    fonts::{MONO, SANS, Style},
    svg::resolve,
};

pub(super) struct Labelled {
    pub(super) svg: Vec<u8>,
    /// What the author calls the diagram and says about it, or else its type.
    pub(super) alt: String,
}

/// Whether a CSS `font-family` asks for characters of equal width.
pub(super) fn is_mono(family: &str) -> bool {
    let family = family.to_ascii_lowercase();
    ["mono", "courier", "consolas", "menlo"]
        .iter()
        .any(|name| family.contains(name))
}

pub(super) fn main_font(is_mono: bool) -> &'static str {
    if is_mono { MONO } else { SANS }
}

/// Names a font that has every character for each part of the text.
pub(super) fn label(svg: &str) -> Result<Labelled, String> {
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
pub(super) struct Element {
    role: Role,
    pub(super) is_mono: bool,
    pub(super) style: Style,
    /// `None` for a size not in pixels.
    pub(super) size: Option<f64>,
    pub(super) spacing: f64,
    /// How much of a line is before its position: none, half or all.
    pub(super) anchor: f64,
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
            size: Some(16.0),
            ..Element::default()
        })
    }

    fn tag(&mut self, tag: &BytesStart<'_>) -> Result<(BytesStart<'static>, Element), String> {
        let mut element = self.current();
        if tag.name().as_ref() == "text" {
            element.role = Role::Drawn;
            self.start = Some(0.0);
        }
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
                "font-size" => element.size = number(),
                "letter-spacing" => element.spacing = number().unwrap_or_default(),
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

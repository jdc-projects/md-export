//! The fonts our plugins share, and what they do with text.

pub mod fonts;
pub mod labels;
mod lines;

use quick_xml::{
    Reader,
    escape::unescape,
    events::{BytesRef, Event},
};

/// The text an SVG draws, with its tags.
#[must_use]
pub fn svg_text(data: &[u8]) -> String {
    let mut reader = Reader::from_str(str::from_utf8(data).unwrap_or_default());
    let mut found = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Text(text)) => found.push_str(&text),
            Ok(Event::CData(text)) => found.push_str(&text),
            Ok(Event::GeneralRef(entity)) => found.push_str(&resolve(&entity)),
            Ok(Event::Eof) | Err(_) => return found,
            Ok(_) => {}
        }
    }
}

/// The text an entity stands for, or none if it is unknown.
pub(crate) fn resolve(entity: &BytesRef<'_>) -> String {
    let written = format!("&{};", &**entity);
    unescape(&written).unwrap_or_default().into_owned()
}

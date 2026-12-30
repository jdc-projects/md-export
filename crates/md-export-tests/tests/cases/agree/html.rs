use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use quick_xml::{
    Reader as Xml,
    escape::unescape,
    events::{BytesStart, Event},
};

use super::{Content, Part, Reader};
use crate::{Result, pdf::squeeze};

/// Elements that are of the page, not of the document, by name and by class or role.
const LEFT_OUT: [(&str, &str); 6] = [
    ("head", ""),
    ("header", "band"),
    ("footer", "band"),
    ("div", "band"),
    ("a", "doc-noteref"), // its number, which the others have elsewhere
    ("a", "doc-backlink"),
];

pub(super) fn read(html: &str) -> Result<Content> {
    let mut xml = Xml::from_str(html);
    let mut reader = Reader::default();
    let mut open = vec![]; // for each element, whether it is a part of its own
    let mut left_out = None;
    let mut depth = 0;
    loop {
        match xml.read_event()? {
            Event::Start(tag) => {
                if left_out.is_none() && is_left_out(&tag)? {
                    left_out = Some(open.len());
                }
                let is_part = left_out.is_none() && start(&tag, &mut reader, depth)?;
                let name = tag.name().as_ref().to_owned();
                depth += usize::from(is_list(&name));
                open.push((name, is_part));
            }
            Event::Empty(tag) if left_out.is_none() => {
                if start(&tag, &mut reader, depth)? {
                    reader.end()?;
                }
            }
            Event::End(_) => {
                let (name, is_part) = open.pop().ok_or("an end without a start")?;
                depth -= usize::from(is_list(&name));
                if is_part {
                    reader.end()?;
                }
                if left_out == Some(open.len()) {
                    left_out = None;
                }
            }
            Event::Text(text) if left_out.is_none() => reader.text(&text),
            Event::GeneralRef(name) if left_out.is_none() => {
                reader.text(&unescape(&format!("&{};", &*name))?);
            }
            Event::Eof => return Ok(reader.finish()),
            _ => {}
        }
    }
}

/// All that the page has to say, also in attributes and in pictures with text, in small letters and without whitespace.
pub(super) fn all_words(html: &str) -> Result<String> {
    let mut found = String::new();
    let mut pictures = vec![];
    let mut xml = Xml::from_str(html);
    loop {
        match xml.read_event()? {
            Event::Start(tag) | Event::Empty(tag) => {
                for attribute in tag.attributes() {
                    let value = attribute?.value;
                    let picture = value.strip_prefix("data:image/svg+xml;base64,");
                    pictures.extend(picture.map(|data| BASE64_STANDARD.decode(data)));
                    found += &unescape(picture.map_or(&*value, |_| ""))?;
                }
            }
            Event::Text(text) => found += &text,
            Event::GeneralRef(name) => found += &unescape(&format!("&{};", &*name))?,
            Event::Eof => break,
            _ => {}
        }
    }
    found = squeeze(&found).to_lowercase();
    for picture in pictures {
        found += &all_words(&String::from_utf8(picture?)?)?;
    }
    Ok(found)
}

fn is_list(name: &str) -> bool {
    ["ol", "ul"].contains(&name)
}

fn attribute(tag: &BytesStart, name: &str) -> Result<Option<String>> {
    for attribute in tag.attributes() {
        let attribute = attribute?;
        if attribute.key.as_ref() == name {
            return Ok(Some(unescape(&attribute.value)?.into_owned()));
        }
    }
    Ok(None)
}

fn is_left_out(tag: &BytesStart) -> Result<bool> {
    let class = attribute(tag, "class")?.unwrap_or_default();
    let role = attribute(tag, "role")?.unwrap_or_default();
    let name = tag.name();
    // Such as the dot of an item.
    if attribute(tag, "aria-hidden")?.is_some() {
        return Ok(true);
    }
    Ok(LEFT_OUT.iter().any(|(element, kind)| {
        name.as_ref() == *element
            && (kind.is_empty() || role == *kind || class.split(' ').any(|class| class == *kind))
    }))
}

/// As a browser reads it, which also takes a place with a space.
fn address(target: String) -> Result<String> {
    match target.strip_prefix('#') {
        Some(name) => Ok(format!("#{}", percent_decode_str(name).decode_utf8()?)),
        None => Ok(target),
    }
}

/// Whether it starts a part that ends with the element.
fn start(tag: &BytesStart, reader: &mut Reader, depth: usize) -> Result<bool> {
    let id = attribute(tag, "id")?;
    let name = tag.name();
    let is_note = name.as_ref() == "li" && id.as_ref().is_some_and(|id| id.starts_with("note:"));
    if let Some(id) = id.filter(|_| !is_note) {
        reader.place(&id);
    }
    let part = match name.as_ref() {
        "li" if is_note => Part::Note,
        "li" => {
            // Notes are a list of their own.
            reader.item(depth - reader.around.len());
            return Ok(false);
        }
        "td" | "th" => Part::Cell,
        "a" => match attribute(tag, "href")? {
            Some(target) => Part::Link(address(target)?),
            None => return Ok(false),
        },
        "img" => {
            let [alt, title] = ["alt", "title"].map(|name| attribute(tag, name));
            reader.picture(&alt?.unwrap_or_default(), &title?.unwrap_or_default());
            return Ok(false);
        }
        "input" => {
            reader.tick(attribute(tag, "checked")?.is_some());
            return Ok(false);
        }
        name => match name.strip_prefix('h').map(str::parse) {
            Some(Ok(level)) => Part::Heading(level),
            _ => return Ok(false),
        },
    };
    reader.start(part);
    Ok(true)
}

use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use quick_xml::{
    Reader as Xml,
    escape::unescape,
    events::{BytesStart, Event},
};

use super::{Content, Part, Reader, is_right_to_left};
use crate::{Result, html::PHRASING, pdf::squeeze};

/// Elements that are of the page, not of the document, by name and by class or role.
const LEFT_OUT: [(&str, &str); 7] = [
    ("head", ""),
    ("header", "band"),
    ("footer", "band"),
    ("div", "band"),
    ("a", "doc-noteref"), // its number, which the others have elsewhere
    ("sup", "noteref"),   // in a link, where it is not one itself
    ("a", "doc-backlink"),
];

pub(super) fn read(html: &str) -> Result<Content> {
    let mut xml = Xml::from_str(html);
    let mut reader = Reader::default();
    let mut open = vec![]; // for each element, whether it is a part of its own
    let mut left_out = None;
    let mut is_number = false; // of a note
    let mut lists: Vec<Option<u32>> = vec![]; // the number of the next item of each
    loop {
        match xml.read_event()? {
            Event::Start(tag) => {
                if left_out.is_none() && is_left_out(&tag)? {
                    left_out = Some(open.len());
                    let kinds = [attribute(&tag, "role")?, attribute(&tag, "class")?];
                    let mut kinds = kinds.iter().flatten();
                    is_number = kinds.any(|kind| kind.ends_with("noteref"));
                }
                let is_part = left_out.is_none() && start(&tag, &mut reader, &mut lists)?;
                let name = tag.name().as_ref().to_owned();
                if is_list(&name) {
                    let first = attribute(&tag, "start")?.map_or(Ok(1), |first| first.parse())?;
                    let has_own_mark =
                        attribute(&tag, "style")?.is_some_and(|style| style.contains("list-style"));
                    lists.push((name == "ol" && !has_own_mark).then_some(first));
                }
                open.push((name, is_part));
            }
            Event::Empty(tag) if left_out.is_none() => {
                if start(&tag, &mut reader, &mut lists)? {
                    reader.end()?;
                }
            }
            Event::End(_) => {
                let (name, is_part) = open.pop().ok_or("an end without a start")?;
                if is_list(&name) {
                    lists.pop();
                }
                if is_part {
                    reader.end()?;
                }
                if left_out == Some(open.len()) {
                    left_out = None;
                }
            }
            Event::Text(text) if left_out.is_none() => reader.text(&text),
            Event::Text(number) if std::mem::take(&mut is_number) => reader.reference(&number),
            Event::GeneralRef(name) if left_out.is_none() => {
                reader.text(&unescape(&format!("&{};", &*name))?);
            }
            Event::Eof => {
                // Signs alone are drawn from right to left there too, which nothing in the PDF tells.
                let has_letters = reader.found.text.chars().any(is_right_to_left);
                reader.found.is_reordered |= html.contains(" dir=\"rtl\"") && !has_letters;
                return Ok(reader.finish());
            }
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
            Event::Start(tag) if tag.name().as_ref() == "style" => {
                xml.read_to_end(tag.name())?;
            }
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
fn start(tag: &BytesStart, reader: &mut Reader, lists: &mut [Option<u32>]) -> Result<bool> {
    let id = attribute(tag, "id")?;
    let name = tag.name();
    let is_note = name.as_ref() == "li" && id.as_ref().is_some_and(|id| id.starts_with("note:"));
    if let Some(id) = id.filter(|_| !is_note) {
        reader.place(&id);
    }
    if !PHRASING.contains(&name.as_ref()) {
        reader.paragraph();
    }
    reader.found.has_frames |= ["blockquote", "details", "div"].contains(&name.as_ref());
    let part = match name.as_ref() {
        "li" if is_note => {
            let id = attribute(tag, "id")?.unwrap_or_default();
            Part::Note(id.trim_start_matches("note:").into())
        }
        "li" => {
            // Notes are a list of their own.
            let depth = lists.len() - reader.around.len();
            let next = lists.last_mut().ok_or("an item is in no list")?;
            reader.item(depth, *next);
            *next = next.map(|number| number + 1);
            return Ok(false);
        }
        "tr" => {
            reader.found.rows += 1;
            return Ok(false);
        }
        "thead" => Part::Header,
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

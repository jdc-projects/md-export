use std::mem::replace;

use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use quick_xml::{
    Reader, Writer, XmlVersion,
    escape::resolve_predefined_entity,
    events::{BytesRef, BytesStart, BytesText, Event},
};

mod size;

/// SVGs embedded inside one another deeper than this are removed.
const MAX_EMBEDDED: usize = 4;

pub(crate) struct Cleaned {
    pub(crate) data: Vec<u8>,
    pub(crate) removed: usize,
}

pub(crate) fn is_svg(data: &[u8]) -> bool {
    let Ok(text) = str::from_utf8(data) else {
        return false;
    };
    let mut reader = Reader::from_str(text);
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag) | Event::Empty(tag)) => {
                return tag.local_name().as_ref() == "svg";
            }
            Ok(Event::Eof) | Err(_) => return false,
            Ok(_) => {}
        }
    }
}

/// Removes everything an SVG would load from elsewhere, leaving `#fragment` and `data:` references, and gives it a size
/// and the namespace that browsers and Typst want.
pub(crate) fn clean(data: &[u8]) -> Result<Cleaned, String> {
    clean_nested(data, 0)
}

pub(crate) fn resolve(entity: &BytesRef<'_>) -> String {
    match entity.resolve_char_ref() {
        Ok(Some(character)) => character.into(),
        _ => resolve_predefined_entity(entity).unwrap_or_default().into(),
    }
}

fn clean_nested(data: &[u8], depth: usize) -> Result<Cleaned, String> {
    let text = str::from_utf8(data).map_err(|e| e.to_string())?;
    let mut reader = Reader::from_str(text);
    let mut writer = Writer::new(Vec::with_capacity(data.len()));
    let mut cleaner = Cleaner { depth, removed: 0 };
    let mut style: Option<String> = None;
    let mut is_root = depth == 0;
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        if let Some(css) = &mut style {
            // Cleaned as a whole, as a reference may be split between these.
            match &event {
                Event::Text(text) => css.push_str(text),
                Event::CData(text) => css.push_str(text),
                Event::GeneralRef(entity) => css.push_str(&resolve(entity)),
                _ => {}
            }
            if !matches!(event, Event::Start(_) | Event::End(_) | Event::Eof) {
                continue;
            }
            let css = Event::Text(BytesText::new(&cleaner.css(css)).into_owned());
            writer.write_event(css).map_err(|e| e.to_string())?;
            style = None;
        }
        let event = match event {
            Event::Eof => break,
            // Entities could hide a reference from the checks below.
            Event::DocType(text) if find(&text, "<!entity").is_some() => {
                return Err("SVGs that declare entities are not supported".into());
            }
            Event::DocType(_) => continue,
            Event::PI(instruction) => {
                cleaner.removed += usize::from(instruction.starts_with("xml-stylesheet"));
                continue;
            }
            Event::Start(tag) => {
                style = (tag.local_name().as_ref() == "style").then(String::new);
                let tag = cleaner.tag(&tag)?;
                Event::Start(if replace(&mut is_root, false) {
                    size::complete(named(&tag, text))
                } else {
                    tag
                })
            }
            Event::Empty(tag) => Event::Empty(cleaner.tag(&tag)?), // as the root, it draws nothing
            other => other,
        };
        writer.write_event(event).map_err(|e| e.to_string())?;
    }
    Ok(Cleaned {
        data: writer.into_inner(),
        removed: cleaner.removed,
    })
}

/// With the namespaces that it lacks, as the HTML that it may be from needs none. They are first, as Typst looks for them only near the
/// start.
fn named(root: &BytesStart<'static>, whole: &str) -> BytesStart<'static> {
    let has = |name: &str| {
        let mut attributes = root.attributes().flatten();
        attributes.any(|one| one.key.as_ref() == name)
    };
    let mut named = BytesStart::new(root.name().as_ref().to_owned());
    if root.name().as_ref() == "svg" && !has("xmlns") {
        named.push_attribute(("xmlns", "http://www.w3.org/2000/svg"));
    }
    if whole.contains("xlink:") && !whole.contains("xmlns:xlink") {
        named.push_attribute(("xmlns:xlink", "http://www.w3.org/1999/xlink"));
    }
    for attribute in root.attributes().flatten() {
        named.push_attribute(attribute);
    }
    named
}

struct Cleaner {
    depth: usize,
    removed: usize,
}

impl Cleaner {
    fn tag(&mut self, tag: &BytesStart<'_>) -> Result<BytesStart<'static>, String> {
        let name = tag.name().as_ref().to_owned();
        let is_link = tag.local_name().as_ref() == "a";
        let mut clean = BytesStart::new(name);
        for attribute in tag.attributes() {
            let attribute = attribute.map_err(|e| e.to_string())?;
            let key = attribute.key;
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(|e| e.to_string())?;
            let value = match key.local_name().as_ref() {
                "href" if is_link => Some(value.into_owned()),
                "href" | "src" => self.reference(&value),
                "base" => self.remove(),
                name if name.starts_with("aria-") || name.starts_with("data-") => {
                    Some(value.into_owned())
                }
                _ => Some(self.css(&value)),
            };
            if let Some(value) = value {
                clean.push_attribute((key.as_ref(), value.as_str()));
            }
        }
        Ok(clean)
    }

    fn remove(&mut self) -> Option<String> {
        self.removed += 1;
        None
    }

    fn reference(&mut self, value: &str) -> Option<String> {
        let value = value.trim();
        if value.is_empty() || value.starts_with('#') {
            return Some(value.into());
        }
        let Some((head, body)) = value
            .get(..5)
            .filter(|start| start.eq_ignore_ascii_case("data:"))
            .and_then(|_| value[5..].split_once(','))
        else {
            return self.remove();
        };
        let head = head.to_ascii_lowercase();
        let data = if head.ends_with(";base64") {
            let packed: String = body.split_whitespace().collect();
            BASE64_STANDARD.decode(packed).unwrap_or_default()
        } else {
            percent_decode_str(body).collect()
        };
        let is_plain = ["image/", "font/", "application/font", "application/x-font"]
            .iter()
            .any(|kind| head.starts_with(kind));
        if is_plain && !head.contains("svg") && !is_svg(&data) {
            return Some(value.into());
        }
        if self.depth == MAX_EMBEDDED || !is_svg(&data) {
            return self.remove();
        }
        let Ok(inner) = clean_nested(&data, self.depth + 1) else {
            return self.remove();
        };
        self.removed += inner.removed;
        let packed = BASE64_STANDARD.encode(inner.data);
        Some(format!("data:image/svg+xml;base64,{packed}"))
    }

    /// Replaces `url(...)` with `none`, and drops imports, unless they stay inside the file.
    fn css(&mut self, css: &str) -> String {
        let lower = css.to_ascii_lowercase();
        let mut clean = String::with_capacity(css.len());
        let mut at = 0;
        while at < css.len() {
            let rest = &lower[at..];
            let end = at + token(rest);
            if rest.starts_with("url(") {
                let target = css[at + 4..end].trim_end_matches(')').trim();
                match self.reference(target.trim_matches(['"', '\''])) {
                    // Quoted, as cleaning may have added characters that need it.
                    Some(kept) => clean.extend(["url(\"", &kept.replace('"', "%22"), "\")"]),
                    None => clean.push_str("none"),
                }
            } else if rest.starts_with("@import") {
                self.removed += 1;
            } else {
                clean.push_str(&css[at..end]);
            }
            at = end;
        }
        clean
    }
}

/// The length of the comment, string, `url(...)`, `@import ...;` or other character that `css` starts with.
fn token(css: &str) -> usize {
    if let Some(comment) = css.strip_prefix("/*") {
        return comment.find("*/").map_or(css.len(), |end| end + 4);
    }
    if css.starts_with("url(") {
        return until(css, 4, ')');
    }
    if css.starts_with("@import") {
        return until(css, 7, ';');
    }
    match css.chars().next() {
        Some(quote @ ('"' | '\'')) => string(css, quote),
        Some(other) => other.len_utf8(),
        None => 0,
    }
}

/// The length up to and including `last`, outside any string.
fn until(css: &str, start: usize, last: char) -> usize {
    let mut at = start;
    while let Some(next) = css[at..].chars().next() {
        at += match next {
            '"' | '\'' => string(&css[at..], next),
            _ => next.len_utf8(),
        };
        if next == last {
            break;
        }
    }
    at
}

/// A string ends at its quote, or at the end of the line if that is missing.
fn string(css: &str, quote: char) -> usize {
    let mut characters = css.char_indices().skip(1);
    while let Some((at, next)) = characters.next() {
        match next {
            '\\' => {
                characters.next();
            }
            '\n' => return at,
            _ if next == quote => return at + 1,
            _ => {}
        }
    }
    css.len()
}

fn find(text: &str, lowercase: &str) -> Option<usize> {
    text.to_ascii_lowercase().find(lowercase)
}

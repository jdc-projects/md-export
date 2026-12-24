use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use quick_xml::{
    Reader, Writer, XmlVersion,
    events::{BytesStart, BytesText, Event},
};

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

/// Removes everything an SVG would load from elsewhere, leaving `#fragment` and `data:` references.
pub(crate) fn clean(data: &[u8]) -> Result<Cleaned, String> {
    clean_nested(data, 0)
}

fn clean_nested(data: &[u8], depth: usize) -> Result<Cleaned, String> {
    let text = str::from_utf8(data).map_err(|e| e.to_string())?;
    let mut reader = Reader::from_str(text);
    let mut writer = Writer::new(Vec::with_capacity(data.len()));
    let mut cleaner = Cleaner { depth, removed: 0 };
    let mut in_style = false;
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        let event = match event {
            Event::Eof => break,
            // Entities could hide a reference from the checks below.
            Event::DocType(text) if find(&text, "<!entity").is_some() => {
                return Err("SVGs that declare entities are not supported".into());
            }
            Event::DocType(_) => continue,
            Event::PI(_) => {
                cleaner.removed += 1;
                continue;
            }
            Event::Start(tag) => {
                in_style = tag.local_name().as_ref() == "style";
                Event::Start(cleaner.tag(&tag)?)
            }
            Event::Empty(tag) => Event::Empty(cleaner.tag(&tag)?),
            Event::End(tag) => {
                in_style = false;
                Event::End(tag)
            }
            Event::Text(text) if in_style => {
                Event::Text(BytesText::from_escaped(cleaner.css(&text)))
            }
            Event::CData(text) if in_style => {
                Event::Text(BytesText::new(&cleaner.css(&text)).into_owned())
            }
            other => other,
        };
        writer.write_event(event).map_err(|e| e.to_string())?;
    }
    Ok(Cleaned {
        data: writer.into_inner(),
        removed: cleaner.removed,
    })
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
        if head.starts_with("image/") && !head.contains("svg") && !is_svg(&data) {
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
        let mut clean = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(at) = find(rest, "url(") {
            let (before, url) = rest.split_at(at);
            clean.push_str(before);
            let end = url.find(')').map_or(url.len(), |end| end + 1);
            let target = url[4..end].trim_end_matches(')').trim();
            match self.reference(target.trim_matches(['"', '\''])) {
                Some(kept) => clean.push_str(&format!("url({kept})")),
                None => clean.push_str("none"),
            }
            rest = &url[end..];
        }
        clean.push_str(rest);
        while let Some(at) = find(&clean, "@import") {
            self.removed += 1;
            let end = clean[at..]
                .find(';')
                .map_or(clean.len(), |end| at + end + 1);
            clean.replace_range(at..end, "");
        }
        clean
    }
}

fn find(text: &str, lowercase: &str) -> Option<usize> {
    text.to_ascii_lowercase().find(lowercase)
}

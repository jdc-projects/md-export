//! Checks HTML files as a browser would read them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use base64::{Engine, prelude::BASE64_STANDARD};
use percent_encoding::percent_decode_str;
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use serde::Deserialize;

use crate::{Result, pdf::squeeze};

/// Elements that could run or load something, or change where links lead.
const UNSAFE: [&str; 10] = [
    "script", "iframe", "frame", "object", "embed", "link", "base", "form", "video", "audio",
];
/// What a paragraph may hold.
pub(crate) const PHRASING: [&str; 13] = [
    "a", "strong", "em", "del", "code", "span", "img", "br", "sup", "input", "sub", "kbd", "mark",
];
pub(crate) const SAFE_LINKS: [&str; 8] = [
    "http:", "https:", "mailto:", "tel:", "sms:", "ftp:", "irc:", "xmpp:",
];
/// For a page that brings a font, which must be in the page itself.
const FONT_POLICY: &str = "; font-src data:";
const POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    pub(crate) file: String,
    /// Each must appear as it is, except that data in base64 is `…`.
    has: Vec<String>,
    #[serde(default)]
    absent: Vec<String>,
}

impl Expect {
    pub(crate) fn check(&self, folder: &Path) -> Result<String> {
        let path = folder.join(&self.file);
        let html = fs::read_to_string(path).map_err(|error| format!("{}: {error}", self.file))?;
        check(&html)?;
        let shown = without_data(&html);
        if let Some(missing) = self.has.iter().find(|part| !shown.contains(*part)) {
            return Err(format!("the page lacks {missing:?}:\n{shown}").into());
        }
        if let Some(extra) = self.absent.iter().find(|part| shown.contains(*part)) {
            return Err(format!("the page has {extra:?}:\n{shown}").into());
        }
        Ok(html)
    }
}

fn without_data(html: &str) -> String {
    let mut parts = html.split(";base64,");
    let mut shown = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let end = part.find('"').unwrap_or(part.len());
        shown.push_str(";base64,…");
        shown.push_str(&part[end..]);
    }
    shown
}

/// What must be true of any page: it is well formed, nothing in it runs or loads, and every link inside it leads somewhere.
pub(crate) fn check(html: &str) -> Result<()> {
    check_characters(html)?;
    let mut reader = Reader::from_str(html);
    let mut found = Found::default();
    let mut open = vec![];
    loop {
        match reader.read_event()? {
            Event::Start(tag) => {
                found.add(&tag)?;
                let name = tag.name().as_ref().to_owned();
                check_place(&name, &open)?;
                open.push(name);
            }
            Event::Empty(tag) => {
                found.add(&tag)?;
                check_place(tag.name().as_ref(), &open)?;
            }
            Event::End(_) => drop(open.pop()),
            Event::Eof => break,
            _ => {}
        }
    }
    if let Some(missing) = found.links.iter().find(|name| !found.ids.contains(*name)) {
        return Err(format!("a link leads to #{missing}, which is not there").into());
    }
    let has_font = html.contains("@font-face{");
    let more = if has_font { FONT_POLICY } else { "" };
    if found.policies != 1 || !html.contains(&format!("content=\"{POLICY}{more}\"")) {
        return Err("the policy is not there once".into());
    }
    if html.contains("url(") != has_font || html.replace("url(\"data:font/", "").contains("url(") {
        return Err("the style loads something".into());
    }
    if html.contains("<title></title>") || html.matches("<title>").count() != 1 {
        return Err("there must be one title".into());
    }
    Ok(())
}

/// None may be one that HTML and XML do not allow, or that nobody can see but programs act on.
pub(crate) fn check_characters(text: &str) -> Result<()> {
    let is_wrong = |c: char| {
        c.is_control() && !matches!(c, '\t' | '\n') || matches!(c, '\u{fffe}' | '\u{ffff}')
    };
    text.find(is_wrong).map_or(Ok(()), |at| {
        let start = text[..at]
            .char_indices()
            .rev()
            .nth(30)
            .map_or(0, |(at, _)| at);
        let near: String = text[start..].chars().take(50).collect();
        Err(format!("a control character in {near:?}").into())
    })
}

/// Fails unless each text is there, in the page or an SVG in it.
pub(crate) fn check_text(html: &str, expected: &[String]) -> Result<()> {
    let mut all = text_of(html)?;
    for part in html.split("data:image/svg+xml;base64,").skip(1) {
        let data = part.split('"').next().unwrap_or_default();
        all.push_str(&text_of(&String::from_utf8(
            BASE64_STANDARD.decode(data)?,
        )?)?);
    }
    match expected.iter().find(|text| !all.contains(&words(text))) {
        Some(missing) => Err(format!("the page lacks the text {missing:?}:\n{all}").into()),
        None => Ok(()),
    }
}

/// Those of the texts that are in the page itself.
pub(crate) fn outside_pictures<'a>(html: &str, texts: &'a [String]) -> Result<Vec<&'a String>> {
    let body = html
        .split_once("<body")
        .and_then(|(_, body)| body.split_once("</body>"));
    let (body, _) = body.ok_or("the page has no body")?;
    let all = text_of(&format!("<body{body}</body>"))?;
    let is_there = |text: &&String| all.contains(&words(text));
    Ok(texts.iter().filter(is_there).collect())
}

/// Without whitespace, or the numbers of lists, notes and pages, which a browser draws or has not.
fn words(text: &str) -> String {
    let is_number =
        |character: char| character.is_ascii_digit() || "./\u{21a9}\u{fe0e}".contains(character);
    squeeze(text).replace(is_number, "")
}

fn text_of(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut all = String::new();
    loop {
        match reader.read_event()? {
            Event::Text(text) => all.push_str(&text),
            Event::GeneralRef(name) => {
                let name = format!("&{};", &*name);
                all.push_str(&quick_xml::escape::unescape(&name)?);
            }
            Event::Eof => return Ok(words(&all)),
            _ => {}
        }
    }
}

/// Fails for what is well formed, but a browser would move elsewhere.
fn check_place(name: &str, open: &[String]) -> Result<()> {
    let is_in = |outer: &str| open.iter().any(|name| name == outer);
    if name == "a" && is_in("a") {
        return Err("a link is in another".into());
    }
    if is_in("p") && !PHRASING.contains(&name) {
        return Err(format!("<{name}> is in a paragraph").into());
    }
    Ok(())
}

#[derive(Default)]
struct Found {
    ids: BTreeSet<String>,
    links: BTreeSet<String>,
    policies: usize,
}

impl Found {
    fn add(&mut self, tag: &BytesStart) -> Result<()> {
        let name = tag.name().as_ref().to_owned();
        if UNSAFE.contains(&&*name) {
            return Err(format!("the page has <{name}>").into());
        }
        let mut attributes = BTreeMap::new();
        for attribute in tag.attributes() {
            let attribute = attribute?;
            let value = quick_xml::escape::unescape(&attribute.value)?.into_owned();
            attributes.insert(attribute.key.as_ref().to_owned(), value);
        }
        if let Some(event) = attributes.keys().find(|name| name.starts_with("on")) {
            return Err(format!("<{name}> has {event}").into());
        }
        self.policies += usize::from(attributes.contains_key("http-equiv"));
        if let Some(id) = attributes.remove("id")
            && !self.ids.insert(id.clone())
        {
            return Err(format!("two elements are called {id:?}").into());
        }
        if let Some(source) = attributes.get("src")
            && !source.starts_with("data:image/")
        {
            return Err(format!("<{name}> loads {source:?}").into());
        }
        if name == "img" && !attributes.contains_key("alt") {
            return Err("an image has no alternative text".into());
        }
        if let Some(address) = attributes.remove("href") {
            self.add_link(&address)?;
        }
        Ok(())
    }

    fn add_link(&mut self, address: &str) -> Result<()> {
        if let Some(name) = address.strip_prefix('#') {
            // As a browser reads it, which also takes an ID with a space.
            let name = percent_decode_str(name).decode_utf8()?;
            self.links.insert(name.into());
            return Ok(());
        }
        // Browsers leave out control characters, as in `java&#10;script:`.
        let address = address
            .trim_start_matches(|character: char| character <= ' ')
            .replace(|character: char| character < ' ', "")
            .to_ascii_lowercase();
        let scheme = address.split_once(':').map_or("", |(scheme, _)| scheme);
        let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        let is_safe = !is_scheme || SAFE_LINKS.iter().any(|safe| address.starts_with(safe));
        if is_safe {
            Ok(())
        } else {
            Err(format!("a link leads to {address:?}").into())
        }
    }
}

//! Checks HTML files as a browser would read them.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use serde::Deserialize;

use crate::Result;

/// Elements that could run or load something, or change where links lead.
const UNSAFE: [&str; 10] = [
    "script", "iframe", "frame", "object", "embed", "link", "base", "form", "video", "audio",
];
const SAFE_LINKS: [&str; 5] = ["http:", "https:", "mailto:", "tel:", "ftp:"];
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
    let mut reader = Reader::from_str(html);
    let mut found = Found::default();
    loop {
        match reader.read_event()? {
            Event::Start(tag) | Event::Empty(tag) => found.add(&tag)?,
            Event::Eof => break,
            _ => {}
        }
    }
    if let Some(missing) = found.links.iter().find(|name| !found.ids.contains(*name)) {
        return Err(format!("a link leads to #{missing}, which is not there").into());
    }
    if found.policies != 1 || !html.contains(&format!("content=\"{POLICY}\"")) {
        return Err("the policy is not there once".into());
    }
    if html.contains("<title></title>") || html.matches("<title>").count() != 1 {
        return Err("there must be one title".into());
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
            self.links.insert(name.into());
            return Ok(());
        }
        let start = address.split(['/', '?', '#']).next().unwrap_or_default();
        let is_safe = !start.contains(':') || SAFE_LINKS.iter().any(|safe| start.starts_with(safe));
        if is_safe {
            Ok(())
        } else {
            Err(format!("a link leads to {address:?}").into())
        }
    }
}

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Output,
};

use pdf_extract::{
    Dictionary, Document, Object, ObjectId, decode_text_string, extract_text_from_mem,
};
use serde::Deserialize;

use crate::Result;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Expect {
    /// Where the PDF is, or `-` for stdout.
    pub(crate) file: String,
    pages: usize,
    /// Each must appear, whatever the whitespace.
    pub(crate) text: Vec<String>,
    /// None may appear.
    #[serde(default)]
    absent: Vec<String>,
    /// All of them, in order.
    bookmarks: Option<Vec<String>>,
    /// Accessibility tags that must be used.
    #[serde(default)]
    tags: Vec<String>,
    /// Web addresses that must be linked to.
    #[serde(default)]
    urls: Vec<String>,
    /// Alternative texts that must be used.
    #[serde(default)]
    alts: Vec<String>,
    /// Headings that must be linked to, by the names GitHub gives them.
    #[serde(default)]
    headings: Vec<String>,
    /// The page of places that other files can link to, by name.
    #[serde(default)]
    places: std::collections::BTreeMap<String, u32>,
    #[serde(default)]
    info: std::collections::BTreeMap<String, String>,
    lang: Option<String>,
    /// Whether to compare the pages with the approved images; not where system fonts are used.
    #[serde(default = "yes")]
    pub(crate) look: bool,
}

fn yes() -> bool {
    true
}

impl Expect {
    pub(crate) fn read(&self, folder: &Path, output: &Output) -> Result<Vec<u8>> {
        if self.file == "-" {
            return Ok(output.stdout.clone());
        }
        Ok(fs::read(folder.join(&self.file)).map_err(|error| format!("{}: {error}", self.file))?)
    }

    pub(crate) fn check(&self, data: &[u8]) -> Result<()> {
        if !data.starts_with(b"%PDF-") {
            return Err("something else is before the PDF".into());
        }
        let pdf = Document::load_mem(data)?;
        same("pages", &pdf.get_pages().len(), &self.pages)?;

        let text = squeeze(&extract_text_from_mem(data)?);
        if let Some(missing) = self.text.iter().find(|part| !text.contains(&squeeze(part))) {
            return Err(format!("the text lacks {missing:?}:\n{text}").into());
        }
        if let Some(extra) = self
            .absent
            .iter()
            .find(|part| text.contains(&squeeze(part)))
        {
            return Err(format!("the text has {extra:?}:\n{text}").into());
        }

        if let Some(expected) = &self.bookmarks {
            let mut titles = vec![];
            if let Ok(outlines) = follow(&pdf, pdf.catalog()?, b"Outlines") {
                bookmarks(&pdf, outlines, &mut titles)?;
            }
            same("bookmarks", &titles, expected)?;
        }
        for (key, expected) in &self.info {
            let info = follow(&pdf, &pdf.trailer, b"Info")?;
            let value = info.get(key.as_bytes()).map_err(|_| format!("no {key}"))?;
            same(key, &decode_text_string(value)?, expected)?;
        }
        if let Some(expected) = &self.lang {
            let actual = decode_text_string(pdf.catalog()?.get(b"Lang")?)?;
            same("language", &actual, expected)?;
        }
        has_all("tags", &values(&pdf, b"S"), &self.tags)?;
        has_all("web addresses", &values(&pdf, b"URI"), &self.urls)?;
        has_all("links to headings", &values(&pdf, b"Dest"), &self.headings)?;
        for (name, page) in &self.places {
            same(name, &page_of(&pdf, name)?, page)?;
        }
        has_all("alternative texts", &values(&pdf, b"Alt"), &self.alts)
    }
}

fn same<T: PartialEq + std::fmt::Debug>(name: &str, actual: &T, expected: &T) -> Result<()> {
    if actual == expected {
        return Ok(());
    }
    Err(format!("{name}: {actual:?}, not {expected:?}").into())
}

fn has_all(name: &str, actual: &BTreeSet<String>, expected: &[String]) -> Result<()> {
    match expected.iter().find(|value| !actual.contains(*value)) {
        Some(missing) => Err(format!("the {name} lack {missing}: {actual:?}").into()),
        None => Ok(()),
    }
}

pub(crate) fn squeeze(text: &str) -> String {
    text.split_whitespace().collect()
}

fn follow<'a>(pdf: &'a Document, from: &'a Dictionary, key: &[u8]) -> Result<&'a Dictionary> {
    Ok(pdf.dereference(from.get(key)?)?.1.as_dict()?)
}

fn bookmarks(pdf: &Document, parent: &Dictionary, titles: &mut Vec<String>) -> Result<()> {
    let mut next = follow(pdf, parent, b"First").ok();
    while let Some(item) = next {
        titles.push(decode_text_string(item.get(b"Title")?)?);
        bookmarks(pdf, item, titles)?;
        next = follow(pdf, item, b"Next").ok();
    }
    Ok(())
}

/// The number of the page that a link from another file to `name` opens.
fn page_of(pdf: &Document, name: &str) -> Result<u32> {
    let places = places(pdf)?;
    let page = places
        .get(name)
        .ok_or_else(|| format!("no place is called {name}"))?;
    let mut pages = pdf.get_pages().into_iter();
    let number = pages.find_map(|(number, id)| (id == *page).then_some(number));
    Ok(number.ok_or("a place is on no page")?)
}

/// The names of all fonts.
pub(crate) fn fonts(data: &[u8]) -> Result<BTreeSet<String>> {
    let pdf = Document::load_mem(data)?;
    let fonts = pdf
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok());
    let names = fonts.filter_map(|font| font.get(b"BaseFont").ok()?.as_name().ok());
    Ok(names
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// The page of each place that links can lead to, by name.
pub(crate) fn places(pdf: &Document) -> Result<BTreeMap<String, ObjectId>> {
    let mut found = BTreeMap::new();
    let names = follow(pdf, pdf.catalog()?, b"Names");
    let Ok(places) = names.and_then(|names| follow(pdf, names, b"Dests")) else {
        return Ok(found);
    };
    let (pairs, _) = pdf
        .dereference(places.get(b"Names")?)?
        .1
        .as_array()?
        .as_chunks::<2>();
    for [name, place] in pairs {
        let place = match pdf.dereference(place)?.1 {
            Object::Dictionary(place) => place.get(b"D")?.as_array()?,
            place => place.as_array()?,
        };
        let name = String::from_utf8_lossy(name.as_str()?).into_owned();
        found.insert(name, place[0].as_reference()?);
    }
    Ok(found)
}

/// Every name or string under `key`, anywhere in the file.
fn values(pdf: &Document, key: &[u8]) -> BTreeSet<String> {
    fn visit(object: &Object, key: &[u8], found: &mut BTreeSet<String>) {
        match object {
            Object::Array(items) => items.iter().for_each(|item| visit(item, key, found)),
            Object::Dictionary(entries) => {
                if let Ok(Object::Name(text) | Object::String(text, _)) = entries.get(key) {
                    found.insert(String::from_utf8_lossy(text).into_owned());
                }
                entries
                    .iter()
                    .for_each(|(_, value)| visit(value, key, found));
            }
            _ => {}
        }
    }
    let mut found = BTreeSet::new();
    for object in pdf.objects.values() {
        visit(object, key, &mut found);
    }
    found
}

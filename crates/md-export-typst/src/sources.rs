//! The files that Typst can see.

use std::collections::HashMap;

use md_export_contract::{Asset, ImageFormat};
use md_export_text::fonts::{EMOJI, Fonts};
use serde_json::Value;
use typst::{
    Library, LibraryExt, World,
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime, Duration},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};

use crate::{
    page::Assets,
    words::{AS_EMOJI, JOINER},
};

/// The template, by the names that its files know each other by. The first has the page.
const TEMPLATE: [(&str, &str); 10] = [
    ("page.typ", include_str!("template/page.typ")),
    ("boxes.typ", include_str!("template/boxes.typ")),
    ("design.typ", include_str!("template/design.typ")),
    ("draw.typ", include_str!("template/draw.typ")),
    ("headings.typ", include_str!("template/headings.typ")),
    ("notes.typ", include_str!("template/notes.typ")),
    ("pictures.typ", include_str!("template/pictures.typ")),
    ("running.typ", include_str!("template/running.typ")),
    ("tables.typ", include_str!("template/tables.typ")),
    ("words.typ", include_str!("template/words.typ")),
];

/// The only files Typst can see. The document is data, never Typst source.
pub(crate) struct Sources {
    library: LazyHash<Library>,
    fonts: &'static Fonts,
    template: [Source; TEMPLATE.len()],
    files: HashMap<FileId, Bytes>,
}

impl Sources {
    pub(crate) fn new(data: Value, assets: Assets, fonts: &'static Fonts) -> Self {
        let id = |name: &str| {
            let path = VirtualPath::new(name).expect("names have no unusual characters");
            RootedPath::new(VirtualRoot::Project, path).intern()
        };
        let mut files: HashMap<_, _> = assets
            .into_iter()
            .map(|(name, asset)| (id(&name), Bytes::new(drawable(asset))))
            .collect();
        files.insert(id("document.json"), Bytes::from_string(data.to_string()));
        drop(data); // as the layout needs much memory
        Self {
            library: LazyHash::new(Library::default()),
            fonts,
            template: TEMPLATE.map(|(name, text)| Source::new(id(name), template(name, text))),
            files,
        }
    }
}

#[cfg(not(feature = "other-template"))]
fn template(_: &str, text: &str) -> String {
    text.into()
}

#[cfg(feature = "other-template")]
fn template(name: &str, text: &str) -> String {
    std::env::var_os("MUTATION_TEMPLATE").map_or_else(
        || text.into(),
        |folder| {
            let file = std::path::Path::new(&folder).join(name);
            std::fs::read_to_string(file).expect("the folder has the whole template")
        },
    )
}

/// The file. If it is an SVG, without what joins characters to one emoji, as the library that draws it would leave boxes for
/// every emoji on such a line. That does not happen to those with the font for emoji by name, as from Mermaid.
fn drawable(asset: Asset) -> Vec<u8> {
    let svg = str::from_utf8(&asset.data).ok();
    let svg = svg.filter(|svg| asset.format == ImageFormat::Svg && !svg.contains(EMOJI));
    let Some(svg) = svg.filter(|svg| svg.contains([AS_EMOJI, JOINER])) else {
        return asset.data;
    };
    let mut kept = String::with_capacity(svg.len());
    let mut rest = svg.chars().peekable();
    while let Some(character) = rest.next() {
        // Letters are joined by it too.
        let is_left_out = match character {
            AS_EMOJI => true,
            JOINER => rest.peek().is_some_and(|next| !next.is_alphabetic()),
            _ => false,
        };
        if !is_left_out {
            kept.push(character);
        }
    }
    kept.into()
}

impl World for Sources {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.fonts.book
    }

    fn main(&self) -> FileId {
        self.template[0].id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        let mut template = self.template.iter();
        let found = template.find(|source| source.id() == id);
        found.cloned().ok_or(FileError::AccessDenied)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index)
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

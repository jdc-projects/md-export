use std::{collections::BTreeSet, path::PathBuf, sync::LazyLock};

use typst::{
    foundations::Bytes,
    text::{Font, FontBook, FontInfo},
    utils::LazyHash,
};

macro_rules! embed {
    ($($file:literal),+ $(,)?) => {
        [$(include_bytes!(concat!("../fonts/", $file)) as &[u8]),+]
    };
}

static FILES: [&[u8]; 13] = embed![
    "LibertinusSerif-Regular.otf",
    "LibertinusSerif-Bold.otf",
    "LibertinusSerif-Italic.otf",
    "LibertinusSerif-BoldItalic.otf",
    "DejaVuSansMono.ttf",
    "DejaVuSansMono-Bold.ttf",
    "DejaVuSansMono-Oblique.ttf",
    "DejaVuSansMono-BoldOblique.ttf",
    "Arimo-Regular.ttf",
    "Arimo-Bold.ttf",
    "Arimo-Italic.ttf",
    "Arimo-BoldItalic.ttf",
    "NotoColorEmoji.ttf",
];

static EMBEDDED: LazyLock<Fonts> = LazyLock::new(|| {
    let fonts: Vec<Font> = FILES
        .iter()
        .flat_map(|file| Font::iter(Bytes::new(*file)))
        .collect();
    Fonts {
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        sources: fonts.into_iter().map(Source::Loaded).collect(),
    }
});

static WITH_SYSTEM: LazyLock<Fonts> = LazyLock::new(|| {
    let mut infos: Vec<FontInfo> = infos(&EMBEDDED).cloned().collect();
    let mut sources = EMBEDDED.sources.clone();
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    for face in database.faces() {
        let (fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _)) = &face.source
        else {
            continue;
        };
        let info = database.with_face_data(face.id, FontInfo::new).flatten();
        if let Some(info) = info.filter(|info| !draws_placeholders(&info.family)) {
            infos.push(info);
            sources.push(Source::File(path.clone(), face.index));
        }
    }
    Fonts {
        book: LazyHash::new(FontBook::from_infos(infos)),
        sources,
    }
});

pub(crate) struct Fonts {
    pub(crate) book: LazyHash<FontBook>,
    sources: Vec<Source>,
}

#[derive(Clone)]
enum Source {
    Loaded(Font),
    File(PathBuf, u32),
}

impl Fonts {
    pub(crate) fn get(&self, index: usize) -> Option<Font> {
        match self.sources.get(index)? {
            Source::Loaded(font) => Some(font.clone()),
            Source::File(path, face) => Font::new(Bytes::new(std::fs::read(path).ok()?), *face),
        }
    }
}

/// The fonts a text needs, and the characters the embedded ones, then all of them, lack.
pub(crate) struct Choice {
    pub(crate) fonts: &'static Fonts,
    pub(crate) from_system: String,
    pub(crate) missing: String,
}

pub(crate) fn choose<'a>(texts: impl Iterator<Item = &'a str>) -> Choice {
    let characters: BTreeSet<char> = texts
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace() && !c.is_control() && !is_invisible(*c))
        .collect();
    let lacking = |fonts: &Fonts, characters: &BTreeSet<char>| -> BTreeSet<char> {
        let covered = |c: char| infos(fonts).any(|info| info.coverage.contains(c.into()));
        characters
            .iter()
            .copied()
            .filter(|c| !covered(*c))
            .collect()
    };
    let not_embedded = lacking(&EMBEDDED, &characters);
    if not_embedded.is_empty() {
        return Choice {
            fonts: &EMBEDDED,
            from_system: String::new(),
            missing: String::new(),
        };
    }
    let missing = lacking(&WITH_SYSTEM, &not_embedded);
    Choice {
        fonts: &WITH_SYSTEM,
        from_system: not_embedded.difference(&missing).collect(),
        missing: missing.into_iter().collect(),
    }
}

fn infos(fonts: &Fonts) -> impl Iterator<Item = &FontInfo> {
    (0..fonts.sources.len()).filter_map(|index| fonts.book.info(index))
}

/// Joiners, direction marks, variation selectors and tags, which fonts need not have.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{e0000}'..='\u{e01ef}')
}

/// Fonts that have every character, but only as a box.
fn draws_placeholders(family: &str) -> bool {
    let family = family.to_lowercase().replace(' ', "");
    ["lastresort", "notdef", "adobeblank"]
        .iter()
        .any(|name| family.contains(name))
}

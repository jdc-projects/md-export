use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError},
};

use harfrust::{Buffer, ShapeOptions, ShaperFont};
use typst::{
    foundations::Bytes,
    layout::Abs,
    text::{
        Font, FontAxis, FontBook, FontInfo, FontStretch, FontStyle, FontVariant, FontVariations,
        FontWeight,
    },
    utils::LazyHash,
};
use unicode_segmentation::UnicodeSegmentation;

pub(crate) const SANS: &str = "Arimo";
pub(crate) const MONO: &str = "DejaVu Sans Mono";
const SERIF: &str = "Libertinus Serif";
pub(crate) const EMOJI: &str = "Noto Color Emoji";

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
        shapers: shapers(fonts.len()),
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
            sources.push(Source::File(path.clone(), face.index, OnceLock::new()));
        }
    }
    Fonts {
        book: LazyHash::new(FontBook::from_infos(infos)),
        shapers: shapers(sources.len()),
        sources,
    }
});

pub struct Fonts {
    pub book: LazyHash<FontBook>,
    sources: Vec<Source>,
    /// The same fonts for measuring text, each read when first needed.
    shapers: Vec<OnceLock<Option<harfrust::Font>>>,
}

fn shapers(count: usize) -> Vec<OnceLock<Option<harfrust::Font>>> {
    std::iter::repeat_with(OnceLock::new).take(count).collect()
}

#[derive(Clone)]
enum Source {
    Loaded(Font),
    /// Read when first needed, and kept, as Typst asks for the same font many times.
    File(PathBuf, u32, OnceLock<Option<Font>>),
}

impl Fonts {
    fn shaper(&self, index: usize) -> Option<harfrust::Font> {
        let read = || {
            let font = self.get(index)?;
            let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(font.data().clone());
            harfrust::Font::new(data, font.index())
        };
        self.shapers.get(index)?.get_or_init(read).clone()
    }

    pub fn get(&self, index: usize) -> Option<Font> {
        match self.sources.get(index)? {
            Source::Loaded(font) => Some(font.clone()),
            Source::File(path, face, font) => {
                let read = || Font::new(Bytes::new(std::fs::read(path).ok()?), *face);
                font.get_or_init(read).clone()
            }
        }
    }
}

/// The fonts a text needs, and the characters the embedded ones, then all of them, lack.
pub struct Choice {
    pub fonts: &'static Fonts,
    pub from_system: String,
    pub missing: String,
}

fn choose<'a>(texts: impl Iterator<Item = &'a str>) -> Choice {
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

/// The same for text in a font the user chose, or `None` if there is no such font.
pub fn choose_for<'a>(family: &str, texts: impl Iterator<Item = &'a str>) -> Option<Choice> {
    let family = family.to_lowercase();
    let choice = choose(texts);
    if EMBEDDED.book.contains_family(&family) {
        return Some(choice);
    }
    if !WITH_SYSTEM.book.contains_family(&family) {
        return None;
    }
    let chosen: Vec<_> = infos(&WITH_SYSTEM)
        .filter(|info| info.family.to_lowercase() == family)
        .collect();
    let has = |c: char| chosen.iter().any(|info| info.coverage.contains(c.into()));
    let from_system = choice.from_system.chars().filter(|c| !has(*c)).collect();
    Some(Choice {
        fonts: &WITH_SYSTEM,
        from_system,
        ..choice
    })
}

fn infos(fonts: &Fonts) -> impl Iterator<Item = &FontInfo> {
    (0..fonts.sources.len()).filter_map(|index| fonts.book.info(index))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl From<Style> for FontVariant {
    fn from(style: Style) -> Self {
        Self {
            style: if style.italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
            weight: if style.bold {
                FontWeight::BOLD
            } else {
                FontWeight::REGULAR
            },
            stretch: FontStretch::NORMAL,
        }
    }
}

/// Text that one font can draw.
pub(crate) struct Run {
    pub(crate) text: String,
    pub(crate) family: String,
    font: Option<harfrust::Font>,
    axes: Vec<FontAxis>,
}

/// Splits text wherever another font is needed, preferring `main`, then the embedded ones.
/// Leaves out variation selectors, which the emoji font lacks.
pub(crate) fn runs(text: &str, main: &str, style: Style) -> Vec<Run> {
    let mut runs: Vec<(&Fonts, usize, String)> = vec![];
    for cluster in text.graphemes(true) {
        let Some((fonts, index)) = cover_once(cluster, main, style) else {
            continue;
        };
        let cluster = cluster.chars().filter(|c| !is_variation_selector(*c));
        match runs.last_mut() {
            Some((last, at, text)) if *at == index && std::ptr::eq(*last, fonts) => {
                text.extend(cluster);
            }
            _ => runs.push((fonts, index, cluster.collect())),
        }
    }
    runs.into_iter()
        .filter_map(|(fonts, index, text)| {
            let info = fonts.book.info(index)?;
            Some(Run {
                text,
                family: info.family.clone(),
                font: fonts.shaper(index),
                axes: info.axes.clone(),
            })
        })
        .collect()
}

type Covers = HashMap<(String, String, Style), Option<(&'static Fonts, usize)>>;

/// `cover`, remembered, as it can search every font and the same text is measured many times.
fn cover_once(cluster: &str, main: &str, style: Style) -> Option<(&'static Fonts, usize)> {
    const MOST: usize = 10_000;
    static COVERS: LazyLock<Mutex<Covers>> = LazyLock::new(Mutex::default);
    let key = (cluster.to_owned(), main.to_owned(), style);
    let covers = || COVERS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = covers().get(&key) {
        return *found;
    }
    let found = cover(cluster, main, style.into());
    let mut covers = covers();
    if covers.len() >= MOST {
        covers.clear();
    }
    covers.insert(key, found);
    found
}

/// The font to draw a character with, and those joined to it.
fn cover(cluster: &str, main: &str, variant: FontVariant) -> Option<(&'static Fonts, usize)> {
    let has = |family: &str, text: &str| {
        let index = EMBEDDED.book.select(&family.to_lowercase(), variant)?;
        let coverage = &EMBEDDED.book.info(index)?.coverage;
        text.chars()
            .all(|c| c.is_control() || is_invisible(c) || coverage.contains(c.into()))
            .then_some((&*EMBEDDED, index))
    };
    let is_joined = cluster.chars().nth(1).is_some();
    let emoji = is_joined.then(|| has(EMOJI, cluster)).flatten();
    let embedded = |text| {
        [main, SANS, MONO, SERIF, EMOJI]
            .iter()
            .find_map(|name| has(name, text))
    };
    if let Some(found) = emoji.or_else(|| embedded(cluster)) {
        return Some(found);
    }
    // The renderer has the system's fonts only if a character needs them.
    if !choose([cluster].into_iter()).from_system.is_empty() {
        let fonts = &*WITH_SYSTEM;
        if let Some(index) = fonts.book.select_fallback(None, variant, cluster) {
            return Some((fonts, index));
        }
    }
    let first = cluster.chars().next()?;
    embedded(first.encode_utf8(&mut [0; 4])).or_else(|| has(main, ""))
}

/// The width of a text, in ems.
#[must_use]
pub fn width(text: &str, main: &str, style: Style) -> f64 {
    let runs = runs(text, main, style);
    runs.iter().map(|run| run.width(style)).sum()
}

impl Run {
    /// In ems.
    pub(crate) fn width(&self, style: Style) -> f64 {
        let Some(font) = &self.font else {
            return 0.0;
        };
        let variations = FontVariations::resolve(&self.axes, style.into(), Abs::pt(16.0));
        let settings = variations.0.iter();
        let settings = settings.map(|(tag, value)| (harfrust::Tag::new(&tag.to_bytes()), value.0));
        let font = font.instance_builder().variations(settings).build();
        let mut buffer = Buffer::new();
        buffer.push_str(&self.text);
        buffer.guess_segment_properties();
        if harfrust::shape(&ShaperFont::new(&font), &mut buffer, ShapeOptions::new()).is_err() {
            return 0.0;
        }
        let glyphs = buffer.glyph_positions().iter();
        glyphs.map(|glyph| f64::from(glyph.x_advance)).sum::<f64>() / f64::from(font.units_per_em())
    }
}

fn is_variation_selector(c: char) -> bool {
    matches!(c, '\u{fe00}'..='\u{fe0f}')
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

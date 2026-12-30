use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError},
};

use fontdb::FaceInfo;
use harfrust::{Buffer, ShapeOptions, ShaperFont};
use rayon::prelude::*;
use skrifa::{FontRef, MetadataProvider};
use typst::{
    foundations::Bytes,
    layout::Abs,
    text::{
        Coverage, Font, FontAxis, FontBook, FontInfo, FontStretch, FontStyle, FontVariant,
        FontVariations, FontWeight,
    },
    utils::LazyHash,
};
use unicode_segmentation::UnicodeSegmentation;

pub(crate) const SANS: &str = "Arimo";
pub(crate) const MONO: &str = "DejaVu Sans Mono";
const SERIF: &str = "Libertinus Serif";
pub const EMOJI: &str = "Noto Color Emoji";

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
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    let faces: Vec<_> = database.faces().collect();
    let read = |face: &&FaceInfo| {
        let (fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _)) = &face.source
        else {
            return None;
        };
        let info = database.with_face_data(face.id, read_info).flatten()?;
        let source = Source::File(path.clone(), face.index, OnceLock::new());
        (!draws_placeholders(&info.family)).then_some((info, source))
    };
    // At the same time, as there can be hundreds.
    let found: Vec<_> = faces.par_iter().filter_map(read).collect();
    let own = infos(&EMBEDDED).cloned().zip(EMBEDDED.sources.clone());
    let (infos, sources): (Vec<_>, Vec<_>) = own.chain(found).unzip();
    Fonts {
        book: LazyHash::new(FontBook::from_infos(infos)),
        shapers: shapers(sources.len()),
        sources,
    }
});

/// With only the characters that the font can draw. Some name others too, without a shape for them.
fn read_info(data: &[u8], index: u32) -> Option<FontInfo> {
    let mut info = FontInfo::new(data, index)?;
    let shapes = FontRef::from_index(data, index).ok()?.charmap();
    let has_shape = |code: &u32| {
        let shape = shapes.map(*code);
        shape.is_some_and(|shape| shape.to_u32() != 0)
    };
    info.coverage = Coverage::from_vec(info.coverage.iter().filter(has_shape).collect());
    Some(info)
}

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

/// A file of a font that the config names, which is not on the computer as others are.
#[derive(Clone, Debug)]
pub struct Named {
    pub family: String,
    pub weight: u16,
    pub is_italic: bool,
    pub path: PathBuf,
}

impl Named {
    fn is(&self, family: &str) -> bool {
        self.family.eq_ignore_ascii_case(family)
    }

    /// The family and style are those that the config was promised, whatever the file says.
    fn load(&self) -> Result<(FontInfo, Font), String> {
        let wrong = |message: &str| format!("{}: {message}", self.path.display());
        let data = std::fs::read(&self.path).map_err(|error| wrong(&error.to_string()))?;
        let font = Font::new(Bytes::new(data), 0).ok_or_else(|| wrong("not a font"))?;
        let mut info = font.info().clone();
        info.family.clone_from(&self.family);
        info.variant = FontVariant {
            style: if self.is_italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            },
            weight: FontWeight::from_number(self.weight),
            stretch: FontStretch::NORMAL,
        };
        Ok((info, font))
    }
}

/// The fonts a text needs, and the characters that come from the computer's, or that none has.
pub struct Choice {
    pub fonts: &'static Fonts,
    /// Named fonts to try for what the others lack, in order.
    pub fallbacks: Vec<String>,
    pub from_system: String,
    pub missing: String,
}

/// Why text cannot be drawn in the font the user chose.
pub enum NoChoice {
    /// There is none of this name.
    Unknown(String),
    /// It cannot be read.
    Broken(String),
}

/// Chooses the fonts for text in `family`. What that lacks comes from the embedded ones and those in `named`, and only then
/// from the computer's. Some of the text may be in `others`. `drawings` have fonts of their own, which are embedded.
///
/// # Errors
/// If there is no such font, or one that is needed cannot be read.
pub fn choose_for(
    family: &str,
    others: &[&str],
    named: &[Named],
    texts: &[&str],
    drawings: &[String],
) -> Result<Choice, NoChoice> {
    let mut loaded = Loaded::default();
    let is_from_system = !loaded.find(family, named)?;
    let mut needs_system = is_from_system;
    for other in others
        .iter()
        .filter(|other| !other.eq_ignore_ascii_case(family))
    {
        needs_system |= !loaded.find(other, named)?;
    }
    let of = |fonts: &'static Fonts, family: &str| {
        let family = family.to_lowercase();
        infos(fonts).filter(move |info| info.family.to_lowercase() == family)
    };
    let mut texts = lacking(loaded.infos(), characters(texts));
    if is_from_system {
        texts = lacking(of(&WITH_SYSTEM, family), texts);
    }
    let drawings = lacking(infos(&EMBEDDED), characters(drawings));

    // The one for code has letters of many languages, but made for code.
    let mut wanted = texts.clone();
    for family in [family, SERIF, EMOJI] {
        wanted = lacking(of(&EMBEDDED, family), wanted);
    }
    wanted.extend(&drawings);
    let is_new = |font: &&Named| !font.is(family) && !has_family(&EMBEDDED, &font.family);
    let mut fallbacks: Vec<String> = vec![];
    for font in named.iter().filter(is_new) {
        wanted = lacking(loaded.infos(), wanted);
        if wanted.is_empty() {
            break;
        }
        if !fallbacks.contains(&font.family) {
            loaded.add(named.iter().filter(|other| other.is(&font.family)))?;
            fallbacks.push(font.family.clone());
        }
    }

    let mut lacked = lacking(infos(&EMBEDDED), texts);
    lacked.extend(drawings);
    lacked = lacking(loaded.infos(), lacked);
    let mut missing = BTreeSet::new();
    let mut base = &*EMBEDDED;
    if needs_system || !lacked.is_empty() {
        base = &*WITH_SYSTEM;
        missing = lacking(infos(base), lacked.clone());
    }
    Ok(Choice {
        from_system: lacked.difference(&missing).collect(),
        missing: missing.iter().collect(),
        fonts: loaded.over(base),
        fallbacks,
    })
}

fn has_family(fonts: &Fonts, family: &str) -> bool {
    fonts.book.contains_family(&family.to_lowercase())
}

/// Those that need a font.
fn characters(texts: &[impl AsRef<str>]) -> BTreeSet<char> {
    let all = texts.iter().flat_map(|text| text.as_ref().chars());
    all.filter(|c| !c.is_whitespace() && !c.is_control() && !is_invisible(*c))
        .collect()
}

/// Those of `characters` that no font of `infos` has.
fn lacking<'a>(
    infos: impl Iterator<Item = &'a FontInfo>,
    mut characters: BTreeSet<char>,
) -> BTreeSet<char> {
    for info in infos {
        if characters.is_empty() {
            break;
        }
        characters.retain(|c| !info.coverage.contains((*c).into()));
    }
    characters
}

/// Named fonts that a document needs.
#[derive(Default)]
struct Loaded {
    fonts: Vec<(FontInfo, Font)>,
}

impl Loaded {
    fn add<'a>(&mut self, fonts: impl Iterator<Item = &'a Named>) -> Result<(), NoChoice> {
        let fonts: Result<Vec<_>, _> = fonts.map(Named::load).collect();
        self.fonts.extend(fonts.map_err(NoChoice::Broken)?);
        Ok(())
    }

    /// Whether md-export or the config has the font, and not only the computer.
    fn find(&mut self, family: &str, named: &[Named]) -> Result<bool, NoChoice> {
        if has_family(&EMBEDDED, family) {
            return Ok(true);
        }
        let before = self.fonts.len();
        self.add(named.iter().filter(|font| font.is(family)))?;
        let is_named = self.fonts.len() > before;
        if is_named || has_family(&WITH_SYSTEM, family) {
            Ok(is_named)
        } else {
            Err(NoChoice::Unknown(family.into()))
        }
    }

    fn infos(&self) -> impl Iterator<Item = &FontInfo> {
        self.fonts.iter().map(|(info, _)| info)
    }

    /// These and the fonts of `base`, apart from any of the same name.
    fn over(self, base: &'static Fonts) -> &'static Fonts {
        if self.fonts.is_empty() {
            return base;
        }
        let is_new = |info: &FontInfo| {
            let mut own = self.infos();
            !own.any(|own| own.family.eq_ignore_ascii_case(&info.family))
        };
        let kept = infos(base).zip(&base.sources);
        let kept = kept.filter(|(info, _)| is_new(info));
        let kept: Vec<_> = kept
            .map(|(info, source)| (info.clone(), source.clone()))
            .collect();
        let own = self.fonts.into_iter();
        let own = own.map(|(info, font)| (info, Source::Loaded(font)));
        let (infos, sources): (Vec<_>, Vec<_>) = own.chain(kept).unzip();
        // For as long as the program runs, which is one document.
        Box::leak(Box::new(Fonts {
            book: LazyHash::new(FontBook::from_infos(infos)),
            shapers: shapers(sources.len()),
            sources,
        }))
    }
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
    let lacked = lacking(infos(&EMBEDDED), characters(&[cluster]));
    if !lacked.is_empty() && lacking(infos(&WITH_SYSTEM), lacked.clone()) != lacked {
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

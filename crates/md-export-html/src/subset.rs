//! Makes a copy of a font that holds only what some text needs.
//!
//! Every glyph keeps its number, so the tables that join letters, make ligatures and set the space between them stay as they
//! are. Those that nothing can lead to become empty, which takes next to no space once compressed.

use std::collections::{BTreeMap, BTreeSet};

use read_fonts::{
    FontData, FontRef, ReadError, TableProvider,
    collections::IntSet,
    tables::glyf::Glyph,
    types::{GlyphId, NameId, Tag},
};
use unicode_bidi_mirroring::get_mirrored;
use unicode_normalization::UnicodeNormalization;

/// What browsers may use of a font without being asked to in CSS.
const FEATURES: [&str; 58] = [
    "abvf", "abvs", "akhn", "blwf", "blws", "calt", "ccmp", "cfar", "cjct", "clig", "dnom", "fin2",
    "fin3", "fina", "frac", "half", "haln", "init", "isol", "liga", "ljmo", "locl", "ltra", "ltrm",
    "med2", "medi", "mset", "nukt", "numr", "pref", "pres", "pstf", "psts", "rand", "rclt", "rkrf",
    "rlig", "rphf", "rtla", "rtlm", "rvrn", "stch", "tjmo", "tnum", "vatu", "vert", "vjmo", "vrt2",
    "curs", "dist", "kern", "mark", "mkmk", "abvm", "blwm", "valt", "vkrn", "vpal",
];
/// Any other table is left out. One with coloured glyphs or outlines of another kind makes the font unsuitable.
const TABLES: [&[u8; 4]; 20] = [
    b"BASE", b"GDEF", b"GPOS", b"GSUB", b"OS/2", b"cmap", b"cvt ", b"fpgm", b"gasp", b"glyf",
    b"head", b"hhea", b"hmtx", b"kern", b"loca", b"maxp", b"post", b"prep", b"vhea", b"vmtx",
];
const UNSUITABLE: [&[u8; 4]; 7] = [
    b"CFF ", b"CFF2", b"COLR", b"SVG ", b"CBDT", b"sbix", b"fvar",
];
/// Drawn without being in the text: the numbers of lists, and stand-ins for what a font lacks.
const ALWAYS: &str = " 0123456789.-\u{a0}\u{2010}\u{25cc}";
/// What a font says of who made it and what is allowed, which must stay with it.
const NOTICES: [NameId; 7] = [
    NameId::COPYRIGHT_NOTICE,
    NameId::TRADEMARK,
    NameId::MANUFACTURER,
    NameId::DESIGNER,
    NameId::LICENSE_DESCRIPTION,
    NameId::LICENSE_URL,
    NameId::VERSION_STRING,
];

type Tables = BTreeMap<Tag, Vec<u8>>;
type Glyphs = IntSet<GlyphId>;

/// Gives a copy named `name`, or `None` for a font that this cannot cut down.
///
/// # Errors
/// If the font is broken.
pub(crate) fn subset(font: &[u8], text: &str, name: &str) -> Result<Option<Vec<u8>>, ReadError> {
    let font = FontRef::new(font)?;
    let has = |tag: &&[u8; 4]| font.table_data(Tag::new(tag)).is_some();
    if UNSUITABLE.iter().any(has) {
        return Ok(None);
    }
    let characters = characters(&font, text)?;
    let glyphs = glyphs(&font, &characters)?;
    let mut tables: Tables = TABLES
        .into_iter()
        .filter_map(|tag| {
            let tag = Tag::new(tag);
            Some((tag, font.table_data(tag)?.as_bytes().to_vec()))
        })
        .collect();
    let (outlines, places) = outlines(&font, &glyphs)?;
    tables.insert(Tag::new(b"glyf"), outlines);
    tables.insert(Tag::new(b"loca"), places);
    tables.insert(Tag::new(b"cmap"), character_map(&characters));
    tables.insert(Tag::new(b"name"), names(&font, name)?);
    empty_widths(&mut tables, &glyphs);
    // Places are now 32 bits long.
    set(&mut tables, *b"head", 50, &[0, 1])?;
    // Version 3 has no names of glyphs.
    set(&mut tables, *b"post", 0, &[0, 3, 0, 0])?;
    tables.entry(Tag::new(b"post")).or_default().truncate(32);
    Ok(Some(write(&tables)))
}

fn set(tables: &mut Tables, tag: [u8; 4], at: usize, to: &[u8]) -> Result<(), ReadError> {
    let table = tables.get_mut(&Tag::new(&tag));
    let part = table.and_then(|table| table.get_mut(at..at + to.len()));
    part.ok_or(ReadError::OutOfBounds)?.copy_from_slice(to);
    Ok(())
}

/// The characters of the text that the font has, and those that a browser may use in their place.
fn characters(font: &FontRef, text: &str) -> Result<BTreeMap<u32, GlyphId>, ReadError> {
    let cmap = font.cmap()?;
    let (_, _, map) = cmap.best_subtable().ok_or(ReadError::OutOfBounds)?;
    // A letter and its accent may be one character or two, whichever the font has.
    let mut all: BTreeSet<char> = ALWAYS.chars().collect();
    let mut pending: Vec<_> = text.chars().chain(text.nfc()).collect();
    while let Some(c) = pending.pop() {
        if all.insert(c) {
            pending.extend(parts(c));
        }
    }
    // From right to left, brackets are turned around.
    let mirrored: Vec<_> = all.iter().filter_map(|c| get_mirrored(*c)).collect();
    all.extend(mirrored);
    let all = all.into_iter();
    Ok(all
        .filter_map(|c| Some((c.into(), map.map_codepoint(c)?)))
        .collect())
}

/// What a browser may draw a letter with instead: each of its accents apart, and the letter with the others. So `ế` gives `ê`
/// and an acute accent, and then `e` and a circumflex.
fn parts(c: char) -> Vec<char> {
    let whole: Vec<char> = c.nfd().collect();
    let without = |left_out: usize| {
        let kept = whole.iter().enumerate();
        kept.filter(move |(index, _)| *index != left_out)
            .map(|(_, c)| *c)
            .nfc()
    };
    let parts = (0..whole.len()).flat_map(without);
    parts.chain(whole.iter().copied()).collect()
}

/// The glyphs of the characters, and any that a browser could make of them.
fn glyphs(font: &FontRef, characters: &BTreeMap<u32, GlyphId>) -> Result<Glyphs, ReadError> {
    let mut glyphs = Glyphs::empty();
    glyphs.insert(GlyphId::NOTDEF);
    glyphs.extend(characters.values().copied());
    if let Ok(gsub) = font.gsub() {
        let features: IntSet<Tag> = FEATURES
            .iter()
            .filter_map(|name| Tag::new_checked(name.as_bytes()).ok())
            .collect();
        let features = gsub.collect_features(&IntSet::all(), &IntSet::all(), &features)?;
        let lookups = gsub.collect_lookups(&features)?;
        let count = font.maxp()?.num_glyphs();
        gsub.closure_glyphs_with_num_glyphs(&lookups, &mut glyphs, count.into())?;
    }
    let (outlines, places) = (font.glyf()?, font.loca(None)?);
    let mut pending: Vec<_> = glyphs.iter().collect();
    while let Some(glyph) = pending.pop() {
        if let Some(Glyph::Composite(whole)) = places.get_glyf(glyph, &outlines)? {
            let parts = whole.component_glyphs_and_flags().map(|(part, _)| part);
            pending.extend(parts.filter(|part| glyphs.insert(*part)));
        }
    }
    Ok(glyphs)
}

/// The tables `glyf` and `loca`.
fn outlines(font: &FontRef, glyphs: &Glyphs) -> Result<(Vec<u8>, Vec<u8>), ReadError> {
    let (from, places) = (font.glyf()?, font.loca(None)?);
    let from = from.offset_data();
    let (mut outlines, mut starts) = (vec![], vec![]);
    for glyph in 0..font.maxp()?.num_glyphs() {
        starts.extend(length(&outlines).to_be_bytes());
        if !glyphs.contains(glyph.into()) {
            continue;
        }
        let at = usize::from(glyph);
        let range = places.get_raw(at).zip(places.get_raw(at + 1));
        let (start, end) = range.ok_or(ReadError::OutOfBounds)?;
        let outline = from.slice(start as usize..end as usize);
        outlines.extend(outline.ok_or(ReadError::OutOfBounds)?.as_bytes());
        pad(&mut outlines);
    }
    starts.extend(length(&outlines).to_be_bytes());
    Ok((outlines, starts))
}

/// Compresses better without the widths of what is not there. The last of them also counts for all glyphs after it.
fn empty_widths(tables: &mut Tables, glyphs: &Glyphs) {
    for (header, widths) in [(b"hhea", b"hmtx"), (b"vhea", b"vmtx")] {
        let header = tables.get(&Tag::new(header));
        let count = header.and_then(|header| FontData::new(header).read_at::<u16>(34).ok());
        let Some(widths) = tables.get_mut(&Tag::new(widths)) else {
            continue;
        };
        let (widths, _) = widths.as_chunks_mut::<4>();
        let all_but_last = (0..count.unwrap_or_default().saturating_sub(1)).zip(widths);
        for (_, width) in all_but_last.filter(|(glyph, _)| !glyphs.contains((*glyph).into())) {
            *width = [0; 4];
        }
    }
}

/// The table `cmap`, with one map for all of Unicode.
fn character_map(characters: &BTreeMap<u32, GlyphId>) -> Vec<u8> {
    let mut groups: Vec<[u32; 3]> = vec![];
    for (character, glyph) in characters {
        let glyph = glyph.to_u32();
        match groups.last_mut() {
            Some([start, end, first])
                if *end + 1 == *character && *first + (character - *start) == glyph =>
            {
                *end = *character;
            }
            _ => groups.push([*character, *character, glyph]),
        }
    }
    let groups = groups.as_flattened();
    // Version 0, with 1 map, for platform 3 and encoding 10, at byte 12. That has format 12.
    let mut table = vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
    let size = 16 + 4 * length(groups);
    let numbers = [size, 0, length(groups) / 3];
    let numbers = numbers.iter().chain(groups);
    table.extend(numbers.flat_map(|number| number.to_be_bytes()));
    table
}

/// The table `name`: the font's own notices, but another name, as a licence may keep the font's for unchanged copies.
fn names(font: &FontRef, name: &str) -> Result<Vec<u8>, ReadError> {
    let new = [
        NameId::FAMILY_NAME,
        NameId::UNIQUE_ID,
        NameId::FULL_NAME,
        NameId::POSTSCRIPT_NAME,
    ];
    let new = new.map(|id| (id, name.to_owned()));
    let mut all = BTreeMap::from(new);
    all.insert(NameId::SUBFAMILY_NAME, "Regular".into());
    let from = font.name()?;
    let records = from.name_record().iter();
    for record in records.filter(|record| NOTICES.contains(&record.name_id())) {
        let text = record.string(from.string_data())?.to_string();
        all.entry(record.name_id()).or_insert(text);
    }
    let (mut records, mut texts): (Vec<u16>, Vec<u8>) = (vec![], vec![]);
    for (id, text) in &all {
        let start = texts.len();
        texts.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        // For Windows, in Unicode and English, as browsers expect.
        let size = texts.len() - start;
        records.extend([3, 1, 0x409, id.to_u16(), short(size), short(start)]);
    }
    let header = [0, short(all.len()), short(6 + 12 * all.len())];
    let numbers = header.into_iter().chain(records);
    let mut table: Vec<u8> = numbers.flat_map(u16::to_be_bytes).collect();
    table.extend(texts);
    Ok(table)
}

/// The whole file. Its checksum in `head` is left as it was, as browsers do not look at it.
fn write(tables: &Tables) -> Vec<u8> {
    let count = short(tables.len());
    let log = tables.len().ilog2();
    let range = 16 << log;
    let mut file = vec![0, 1, 0, 0];
    let numbers = [count, range, short(log as usize), count * 16 - range];
    file.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
    let mut start = 12 + 16 * u32::from(count);
    for (tag, table) in tables {
        let words = table.chunks(4).map(|word| {
            let mut whole = [0; 4];
            whole[..word.len()].copy_from_slice(word);
            u32::from_be_bytes(whole)
        });
        let sum = words.fold(0, u32::wrapping_add);
        file.extend(tag.to_be_bytes());
        for number in [sum, start, length(table)] {
            file.extend(number.to_be_bytes());
        }
        start += length(table).next_multiple_of(4);
    }
    for table in tables.values() {
        file.extend(table);
        pad(&mut file);
    }
    file
}

fn pad(data: &mut Vec<u8>) {
    data.resize(data.len().next_multiple_of(4), 0);
}

/// No table comes near this limit, as the file it is from is smaller.
fn length<T>(data: &[T]) -> u32 {
    u32::try_from(data.len()).unwrap_or(u32::MAX)
}

/// The notices of a font take less than this.
fn short(number: usize) -> u16 {
    u16::try_from(number).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use read_fonts::tables::cmap::CmapSubtable;

    use super::*;

    const FONT: &[u8] = include_bytes!("../../md-export-text/fonts/Arimo-Regular.ttf");

    fn text_of(font: &FontRef, id: NameId) -> Option<String> {
        let names = font.name().unwrap();
        let mut all = names.name_record().iter().filter(|own| own.name_id() == id);
        let text = |own: &read_fonts::tables::name::NameRecord| own.string(names.string_data());
        all.next().map(|own| text(own).unwrap().to_string())
    }

    /// Browsers say nothing of a font that is not right. They only draw the text in another.
    #[test]
    fn what_it_keeps_is_as_it_was() {
        let copy = subset(FONT, "\u{e9}f", "Copy").unwrap().unwrap();
        let (font, copy) = (FontRef::new(FONT).unwrap(), FontRef::new(&copy).unwrap());
        let (old, new) = (font.cmap().unwrap(), copy.cmap().unwrap());
        let count = font.maxp().unwrap().num_glyphs();
        assert_eq!(copy.maxp().unwrap().num_glyphs(), count);

        let mapped: String = ('\0'..='\u{ffff}')
            .filter(|c| new.map_codepoint(*c).is_some())
            .collect();
        assert_eq!(mapped, " -.0123456789ef\u{a0}\u{e9}\u{301}\u{2010}\u{25cc}");
        for c in mapped.chars() {
            assert_eq!(new.map_codepoint(c), old.map_codepoint(c), "{c:?}");
        }
        // The digits are next to each other in both.
        let CmapSubtable::Format12(map) = new.subtable(0).unwrap() else {
            panic!("another format");
        };
        assert!(map.num_groups() < 12, "{}", map.num_groups());
        let size = 12 + usize::try_from(map.length()).unwrap();
        assert_eq!(new.offset_data().len(), size);

        let drawn = |font: &FontRef, glyph: u16| {
            let places = font.loca(None).unwrap();
            let glyph = places.get_glyf(glyph.into(), &font.glyf().unwrap());
            glyph.unwrap().map(|glyph| match glyph {
                Glyph::Simple(simple) => simple.offset_data().as_bytes().to_vec(),
                Glyph::Composite(whole) => whole.offset_data().as_bytes().to_vec(),
            })
        };
        let width = |font: &FontRef, glyph: u16| {
            let widths = font.hmtx().unwrap();
            (
                widths.advance(glyph.into()),
                widths.side_bearing(glyph.into()),
            )
        };
        let (mut kept, mut left_out) = (0, 0);
        for glyph in 0..count {
            let is_mapped = mapped
                .chars()
                .any(|c| old.map_codepoint(c) == Some(glyph.into()));
            match drawn(&copy, glyph) {
                None if drawn(&font, glyph).is_none() => {}
                None => {
                    assert!(!is_mapped, "{glyph}");
                    let is_last = glyph + 1 == font.hhea().unwrap().number_of_h_metrics();
                    let none = (Some(0), Some(0));
                    assert!(is_last || width(&copy, glyph) == none, "{glyph}");
                    left_out += 1;
                }
                own => {
                    let was = drawn(&font, glyph).unwrap();
                    assert!(own.unwrap().starts_with(&was), "{glyph}");
                    assert_eq!(width(&copy, glyph), width(&font, glyph), "{glyph}");
                    kept += 1;
                }
            }
        }
        assert!((16..100).contains(&kept), "{kept}");
        assert!(left_out > 1000, "{left_out}");
    }

    #[test]
    fn it_says_who_made_it_under_another_name() {
        let copy = subset(FONT, "a", "Copy").unwrap().unwrap();
        let (font, copy) = (FontRef::new(FONT).unwrap(), FontRef::new(&copy).unwrap());
        for id in NOTICES {
            assert_eq!(text_of(&copy, id), text_of(&font, id), "{id:?}");
        }
        assert!(text_of(&copy, NameId::COPYRIGHT_NOTICE).is_some());
        for id in [NameId::FAMILY_NAME, NameId::FULL_NAME] {
            assert_eq!(text_of(&copy, id).as_deref(), Some("Copy"));
        }
        assert_eq!(
            text_of(&copy, NameId::SUBFAMILY_NAME).as_deref(),
            Some("Regular")
        );
        // Names of glyphs take much room, and nobody needs them.
        assert_eq!(copy.post().unwrap().version().to_major_minor(), (3, 0));
    }

    /// For programs that look for a table by halves.
    #[test]
    fn its_start_says_how_to_find_a_table() {
        let copy = subset(FONT, "a", "Copy").unwrap().unwrap();
        let tables = FontRef::new(&copy).unwrap().table_directory().num_tables();
        assert!((8..16).contains(&tables), "{tables}");
        let numbers = [128, 3, tables * 16 - 128].map(u16::to_be_bytes).concat();
        assert_eq!(copy[6..12], numbers);
    }

    /// Few fonts have all of these letters, and browsers put them together from what there is.
    #[test]
    fn it_has_every_way_to_draw_an_accent() {
        let font = include_bytes!("../../md-export-text/fonts/Arimo-Regular.ttf");
        let copy = subset(font, "\u{1ebf} \u{1ead}", "Copy").unwrap().unwrap();
        let cmap = FontRef::new(&copy).unwrap().cmap().unwrap();
        for c in "\u{1ebf}\u{ea}e\u{302}\u{301}\u{1ead}\u{1ea1}\u{e2}a\u{323}".chars() {
            assert!(cmap.map_codepoint(c).is_some(), "{c:?}");
        }
        assert!(cmap.map_codepoint('b').is_none());
    }
}

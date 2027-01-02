//! Puts a font that the config names in the page, for readers who do not have it.

use std::{fmt::Write, fs};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_contract::{FontFile, FontStyle, Problem};
use md_export_render::problem;
use quick_xml::{Reader, escape::unescape, events::Event};
use read_fonts::{FontRef, TableProvider, types::NameId};
use ttf2woff2::{BrotliQuality, encode};

use crate::subset::subset;

/// Not the font's own name, which its licence may keep for unchanged copies.
pub(crate) const NAME: &str = "md-export text";
/// Those that surely allow a copy with only some of the characters. Any other font is put in the page whole.
const MAY_CHANGE: [&str; 2] = ["OFL-1.1", "Apache-2.0"];
/// The best takes twenty times longer, and saves a tenth.
const QUALITY: u8 = 9;

const BOLD: [&str; 9] = ["strong", "b", "th", "h1", "h2", "h3", "h4", "h5", "h6"];
const ITALIC: [&str; 2] = ["em", "i"];

/// The rules for the styles of `family` that the page needs, or `None` if it is not installed. `body` is all that the page
/// shows.
pub(crate) fn embed(
    family: &str,
    fonts: &[FontFile],
    body: &str,
    name: &str,
) -> Result<Option<String>, Problem> {
    let own = fonts.iter().filter(|font| {
        let is_own = font.family.eq_ignore_ascii_case(family);
        font.path.is_some() && is_own
    });
    let own: Vec<_> = own.collect();
    if own.is_empty() {
        return Ok(None);
    }
    let mut needed: Vec<(&FontFile, String)> = vec![];
    for (index, text) in texts(body).into_iter().enumerate() {
        let (is_bold, is_italic) = (index & 1 != 0, index & 2 != 0);
        let Some(font) = closest(&own, is_bold, is_italic).filter(|_| !text.is_empty()) else {
            continue;
        };
        match needed.iter_mut().find(|(known, _)| *known == font) {
            Some((_, known)) => known.push_str(&text),
            None => needed.push((font, text)),
        }
    }
    let mut css = String::new();
    for (font, text) in needed {
        let rule =
            rule(font, &text, name).map_err(|error| problem(format!("{family}: {error}")))?;
        css.push_str(&rule);
    }
    Ok(Some(css))
}

/// As a browser chooses: the style counts before the weight.
fn closest<'a>(fonts: &[&'a FontFile], is_bold: bool, is_italic: bool) -> Option<&'a FontFile> {
    let has_style = |font: &&&FontFile| (font.style == FontStyle::Italic) == is_italic;
    let mut choice: Vec<_> = fonts.iter().filter(has_style).collect();
    if choice.is_empty() {
        choice = fonts.iter().collect();
    }
    let choice = choice.into_iter().copied();
    if is_bold {
        choice.max_by_key(|font| font.weight)
    } else {
        choice.min_by_key(|font| font.weight)
    }
}

/// The text of the page that is regular, bold, italic, and bold italic. The first has all of it, for browsers to fall back on.
fn texts(body: &str) -> [String; 4] {
    let mut texts = [const { String::new() }; 4];
    let mut reader = Reader::from_str(body);
    let mut open = vec![];
    let mut add = |text: &str, open: &[(bool, bool)]| {
        let is_bold = open.iter().any(|(is_bold, _)| *is_bold);
        let is_italic = open.iter().any(|(_, is_italic)| *is_italic);
        let style = usize::from(is_bold) + 2 * usize::from(is_italic);
        texts[0].push_str(text);
        if style != 0 {
            texts[style].push_str(text);
        }
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                let name = tag.name();
                let has = |names: &[&str]| names.contains(&name.as_ref());
                let is_title = tag.try_get_attribute("class").is_ok_and(|class| {
                    class.is_some_and(|class| ["title", "box-title"].contains(&&*class.value))
                });
                open.push((is_title || has(&BOLD), has(&ITALIC)));
            }
            Ok(Event::End(_)) => drop(open.pop()),
            Ok(Event::Text(text)) => add(&text, &open),
            Ok(Event::GeneralRef(name)) => {
                add(
                    &unescape(&format!("&{};", &*name)).unwrap_or_default(),
                    &open,
                );
            }
            Ok(Event::Eof) | Err(_) => return texts,
            Ok(_) => {}
        }
    }
}

fn rule(font: &FontFile, text: &str, name: &str) -> Result<String, String> {
    let path = font.path.as_deref().unwrap_or_default();
    let data = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let broken = |error: &dyn std::fmt::Display| format!("{path}: not a font that works: {error}");
    let may_change = font.licence.as_deref();
    let may_change = may_change.is_some_and(|licence| MAY_CHANGE.contains(&licence));
    let copy = if may_change {
        subset(&data, text, name).map_err(|error| broken(&error))?
    } else {
        None
    };
    let (kind, file) = match copy {
        Some(copy) => {
            let packed = encode(&copy, BrotliQuality::from(QUALITY));
            ("woff2", packed.map_err(|error| broken(&error))?)
        }
        None => ("ttf", data.clone()),
    };
    let style = match font.style {
        FontStyle::Normal => "normal",
        FontStyle::Italic => "italic",
    };
    let mut rule = notice(&data, font);
    let _ = writeln!(
        rule,
        "@font-face{{font-family:\"{name}\";font-style:{style};font-weight:{};src:url(\"data:font/{kind};base64,{}\")}}",
        font.weight,
        BASE64_STANDARD.encode(file)
    );
    Ok(rule)
}

/// Who made the font and what its licence is, for whoever looks. The font holds it too.
fn notice(data: &[u8], font: &FontFile) -> String {
    let mut parts = vec![format!("From the font {}", font.family)];
    if let Ok(names) = FontRef::new(data).and_then(|font| font.name()) {
        for id in [NameId::COPYRIGHT_NOTICE, NameId::LICENSE_URL] {
            let mut records = names.name_record().iter();
            let record = records.find(|record| record.name_id() == id);
            let text = record.and_then(|record| record.string(names.string_data()).ok());
            parts.extend(text.map(|text| text.to_string()));
        }
    }
    parts.extend(
        font.licence
            .clone()
            .map(|licence| format!("Licence: {licence}")),
    );
    // Nothing in it may end the comment, or the style.
    let text = parts.join(". ").replace(['*', '<', '>', '\\'], " ");
    let words: Vec<_> = text.split_whitespace().collect();
    format!("/* {} */\n", words.join(" "))
}

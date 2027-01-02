//! Chooses the fonts of a document.

use md_export_contract::{Design, FontFile, FontStyle, ImageFormat, Problem, RenderRequest};
use md_export_render::{problem, wrong};
use md_export_text::{
    fonts::{self, Choice, Fonts, Named, NoChoice},
    svg_text,
};

pub(crate) const DEFAULT_FONT: &str = "Libertinus Serif";

/// Whether the config names the font, but it is not installed.
pub(crate) fn is_only_named(family: &str, fonts: &[FontFile]) -> bool {
    let mut fonts = fonts.iter();
    fonts.any(|font| font.path.is_none() && font.family.eq_ignore_ascii_case(family))
}

pub(crate) fn has_character(fonts: &Fonts, family: &str, character: char) -> bool {
    let mut indices = fonts.book.select_family(&family.to_lowercase());
    indices.any(|index| {
        let info = fonts.book.info(index);
        info.is_some_and(|info| info.coverage.contains(character.into()))
    })
}

/// The fonts of a design besides that of the text, by the settings that name them.
pub(crate) fn other_fonts(design: Option<&Design>) -> Vec<(&str, &str)> {
    let fonts = design.into_iter().flat_map(|design| {
        [
            ("heading_font", &design.heading_font),
            ("code_font", &design.code_font),
        ]
    });
    fonts
        .filter_map(|(setting, font)| Some((setting, font.as_deref()?)))
        .collect()
}

/// The fonts for `texts`, some of which may be in `others`, and for those in the drawings of the document.
pub(crate) fn choose_fonts(
    family: &str,
    others: &[(&str, &str)],
    texts: &[&str],
    request: &RenderRequest,
    warnings: &mut Vec<Problem>,
) -> Result<Choice, Problem> {
    let drawings: Vec<_> = request
        .assets
        .values()
        .filter(|asset| asset.format == ImageFormat::Svg)
        .map(|asset| svg_text(&asset.data))
        .collect();
    let named = request.fonts.iter().filter_map(|font| {
        Some(Named {
            family: font.family.clone(),
            weight: font.weight,
            is_italic: font.style == FontStyle::Italic,
            path: font.path.as_ref()?.into(),
        })
    });
    let named: Vec<_> = named.collect();
    let wanted: Vec<_> = others.iter().map(|(_, name)| *name).collect();
    let choice = fonts::choose_for(family, &wanted, &named, texts, &drawings);
    let choice = choice.map_err(|error| match error {
        NoChoice::Unknown(name) => {
            let message = format!(
                "no font named {name:?} here; one from Google Fonts must be in `fonts` in the config"
            );
            let setting = others.iter().find(|(_, other)| *other == name);
            wrong(setting.map_or("font", |(setting, _)| setting), message)
        }
        NoChoice::Broken(message) => problem(message),
    })?;
    for (characters, cause) in [
        (&choice.from_system, "drawn with fonts from this computer"),
        (&choice.missing, "drawn as boxes, as no font has them"),
    ] {
        if !characters.is_empty() {
            warnings.push(problem(format!("{cause}: {characters}")));
        }
    }
    Ok(choice)
}

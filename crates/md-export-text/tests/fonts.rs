//! Which fonts a text gets, and what of them stays in memory in a program that draws many documents.

use std::path::Path;

use md_export_text::{
    fonts::{Choice, Named, choose_for},
    labels::label,
};
use typst::{
    foundations::Bytes,
    layout::Abs,
    text::{Font, FontVariant, FontVariations},
};

const SERIF: &str = "Libertinus Serif";
const MONO: &str = "DejaVu Sans Mono";
/// A letter that only the font for code has, and the file of ours that is "Mine" in these tests.
const ARMENIAN: &str = "Ա";
const NONE: [&str; 0] = [];

fn choose(family: &str, others: &[&str], named: &[Named], text: &str) -> Choice {
    let Ok(choice) = choose_for(family, others, named, &[text], &[]) else {
        panic!("there is such a font");
    };
    choice
}

/// A file of ours under another name.
fn mine(weight: u16, file: &str) -> Named {
    Named {
        family: "Mine".into(),
        weight,
        is_italic: false,
        path: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fonts")
            .join(file),
    }
}

/// One of this computer, if it has any but ours and the one of a Mac that draws placeholders.
fn of_this_computer() -> Option<String> {
    let mut all = fontdb::Database::new();
    all.load_system_fonts();
    let names = all
        .faces()
        .filter_map(|face| Some(face.families.first()?.0.clone()));
    let others = names.filter(|name| {
        let known = [
            "arimo",
            "libertinus",
            "dejavu",
            "noto",
            "lastresort",
            ".lastresort",
        ];
        let name = name.to_lowercase().replace(' ', "");
        !known.iter().any(|known| name.starts_with(known))
    });
    let others: Vec<_> = others.collect();
    let can_be_used = |name: &&String| choose_for(name, &[], &[], &["a"], &[]).is_ok();
    let found = others.iter().find(can_be_used);
    assert!(others.is_empty() || found.is_some(), "none of {others:?}");
    found.cloned()
}

#[test]
fn documents_with_the_same_fonts_share_them() {
    let one = [mine(400, "Arimo-Regular.ttf")];
    let two = [one[0].clone(), mine(700, "Arimo-Bold.ttf")];
    let first = choose("Mine", &[], &one, "A document");
    let again = choose("Mine", &[], &one, "Another");
    assert!(std::ptr::eq(first.fonts, again.fonts));
    let other = choose("Mine", &[], &two, "Another");
    assert!(!std::ptr::eq(first.fonts, other.fonts));
}

#[test]
fn a_font_helps_out_only_where_those_for_text_lack_something() {
    let named = [mine(400, "Arimo-Regular.ttf")];
    let helpers = |family, text| choose(family, &[], &named, text).fallbacks;
    assert_eq!(helpers(SERIF, "a"), NONE);
    // The one for code has it too, but made for code.
    assert_eq!(helpers(SERIF, ARMENIAN), ["Mine"]);
    assert_eq!(helpers(MONO, ARMENIAN), NONE);
    // It cannot help itself.
    assert_eq!(helpers("Mine", "ᚁ"), NONE);
}

#[test]
fn fonts_of_this_computer_are_there_only_if_one_is_asked_for() {
    let alone = choose(SERIF, &[], &[], "a");
    let with_ours = choose(SERIF, &[MONO], &[], "a");
    assert!(std::ptr::eq(alone.fonts, with_ours.fonts));
    let Some(theirs) = of_this_computer() else {
        return;
    };
    let has = |choice: &Choice| choice.fonts.book.contains_family(&theirs.to_lowercase());
    assert!(!has(&alone));
    assert!(has(&choose(SERIF, &[&theirs], &[], "a")));
    assert!(has(&choose(&theirs, &[MONO], &[], "a")));
}

/// A few fonts only say that they have a letter.
fn can_draw(font: &Font, letter: char) -> bool {
    let (variant, variations) = (FontVariant::default(), FontVariations::default());
    let font = font
        .clone()
        .instantiate(variant, Abs::pt(10.0), &variations);
    let shape = font.ttf().glyph_index(letter);
    shape.is_some_and(|shape| shape.0 != 0)
}

/// A letter that a font of this computer has, but none of ours.
fn letter_of_this_computer() -> Option<char> {
    let mut all = fontdb::Database::new();
    all.load_system_fonts();
    let is_theirs = |letter: &char| {
        let choice = choose(SERIF, &[], &[], &letter.to_string());
        letter.is_alphabetic() && !(choice.from_system.is_empty() && choice.missing.is_empty())
    };
    let letters = ('\u{1200}'..'\u{9fff}').step_by(16).filter(is_theirs);
    let letters: Vec<_> = letters.collect();
    let first_in = |data: &[u8], index| {
        let font = Font::new(Bytes::new(data.to_vec()), index)?;
        letters
            .iter()
            .copied()
            .find(|letter| can_draw(&font, *letter))
    };
    // The one of a Mac that draws placeholders has all.
    let is_real = |face: &&fontdb::FaceInfo| !face.post_script_name.contains("LastResort");
    let mut ids = all.faces().filter(is_real).map(|face| face.id);
    ids.find_map(|id| all.with_face_data(id, first_in).flatten())
}

#[test]
fn a_diagram_has_letters_that_only_this_computer_has() {
    let Some(letter) = letter_of_this_computer() else {
        return;
    };
    let svg = format!("<svg><text>a{letter}</text></svg>");
    let svg = label(&svg).expect("an SVG that can be read").svg;
    let svg = String::from_utf8(svg).expect("text");
    assert!(svg.contains(&format!(">{letter}<")), "{svg}");
    let ours = [SERIF, MONO, "Noto Color Emoji"];
    assert!(
        svg.contains("font-family=") && !ours.iter().any(|name| svg.contains(name)),
        "{svg}"
    );
}

#[test]
fn a_letter_comes_from_a_font_that_can_draw_it() {
    let Some(letter) = letter_of_this_computer() else {
        return;
    };
    let text = letter.to_string();
    let fonts = choose(SERIF, &[], &[], &text).fonts;
    let chosen = fonts
        .book
        .select_fallback(None, FontVariant::default(), &text);
    let font = chosen
        .and_then(|index| fonts.get(index))
        .expect("a font for it");
    assert!(
        can_draw(&font, letter),
        "{letter} in {}",
        font.info().family
    );
}

#[test]
fn a_mark_that_no_font_has_changes_no_font() {
    let mark = '\u{10f46}';
    let choice = choose(SERIF, &[], &[], &mark.to_string());
    if !choice.from_system.is_empty() {
        return;
    }
    let text = format!("<text>a{mark}</text>");
    let svg = label(&format!("<svg>{text}</svg>")).expect("an SVG that can be read");
    let svg = String::from_utf8(svg.svg).expect("text");
    assert!(svg.contains(&text), "{svg}");
}

#[test]
fn only_what_typst_would_draw_twice_has_a_font_of_its_own() {
    let whole = |family: &str, text: &str| {
        let whole = choose(family, &[], &[], text).whole;
        whole.into_iter().collect::<Vec<_>>()
    };
    let sign = "-\u{64e}";
    // Letters stay in their word, such as an alef maksura with a mark that the font for code lacks.
    let text = format!("ל{sign} ל\u{5b8} e\u{301} ى\u{670}");
    assert_eq!(whole(SERIF, &text), [(sign.into(), MONO.into())]);
    // That for code lacks it in italics.
    assert_eq!(whole(MONO, &text), [(sign.into(), MONO.into())]);
    let emoji = "👩\u{200d}❤\u{fe0f}\u{200d}👨";
    let found = whole(SERIF, &format!("ל {emoji}"));
    assert_eq!(found, [(emoji.into(), "Noto Color Emoji".into())]);
    // From left to right, nothing is drawn twice.
    assert_eq!(whole(SERIF, &format!("a{sign} {emoji}")), []);
}

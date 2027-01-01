//! Which fonts a text gets, and what of them stays in memory in a program that draws many documents.

use std::path::Path;

use md_export_text::{
    fonts::{Choice, Named, choose_for},
    labels::label,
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

/// One of this computer, if it has any that can be read.
fn of_this_computer() -> Option<String> {
    let mut all = fontdb::Database::new();
    all.load_system_fonts();
    let mut names = all
        .faces()
        .filter_map(|face| Some(face.families.first()?.0.clone()));
    names.find(|name| {
        let is_ours = ["arimo", "libertinus", "dejavu", "noto"];
        !is_ours
            .iter()
            .any(|ours| name.to_lowercase().starts_with(ours))
            && choose_for(name, &[], &[], &["a"], &[]).is_ok()
    })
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

#[test]
fn a_diagram_has_letters_that_only_this_computer_has() {
    let is_theirs = |c: &char| {
        !choose(SERIF, &[], &[], &c.to_string())
            .from_system
            .is_empty()
    };
    let Some(letter) = ('\u{1200}'..'\u{9fff}').step_by(16).find(is_theirs) else {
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

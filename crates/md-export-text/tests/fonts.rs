//! What stays in memory in a program that draws many documents.

use std::path::Path;

use md_export_text::fonts::{Choice, Named, choose_for};

fn choose(named: &[Named], text: &str) -> Choice {
    let Ok(choice) = choose_for("Mine", &[], named, &[text], &[]) else {
        panic!("there is such a font");
    };
    choice
}

#[test]
fn documents_with_the_same_fonts_share_them() {
    let font = |weight, file: &str| Named {
        family: "Mine".into(),
        weight,
        is_italic: false,
        path: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fonts")
            .join(file),
    };
    let one = [font(400, "Arimo-Regular.ttf")];
    let two = [one[0].clone(), font(700, "Arimo-Bold.ttf")];
    let first = choose(&one, "A document");
    assert!(std::ptr::eq(first.fonts, choose(&one, "Another").fonts));
    assert!(!std::ptr::eq(first.fonts, choose(&two, "Another").fonts));
}

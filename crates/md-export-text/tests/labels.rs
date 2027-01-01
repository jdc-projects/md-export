//! What becomes of the text in the SVG of a diagram.

use md_export_text::{
    fonts::{Style, width},
    labels::{Labelled, label},
};

fn labelled(inside: &str) -> Labelled {
    let svg = format!("<svg aria-roledescription=\"flow\">{inside}</svg>");
    label(&svg).expect("an SVG that can be read")
}

fn svg(inside: &str) -> String {
    String::from_utf8(labelled(inside).svg).expect("text")
}

/// Where each part of the text is, if it needs more than one font.
fn places(inside: &str) -> Vec<f64> {
    let svg = svg(inside);
    let parts = svg.split("<tspan x=\"").skip(1);
    let place = |part: &str| part.split_once('"')?.0.parse().ok();
    parts.map(|part| place(part).expect("a number")).collect()
}

#[track_caller]
fn are_near(actual: &[f64], expected: &[f64]) {
    let is_near = |(one, other): (&f64, &f64)| (one - other).abs() < 0.01;
    let is_same = actual.len() == expected.len() && actual.iter().zip(expected).all(is_near);
    assert!(is_same, "{actual:?}, not {expected:?}");
}

/// Of Latin letters, in pixels at the usual size.
fn wide(text: &str) -> f64 {
    width(text, "Arimo", Style::default()) * 16.0
}

#[test]
fn the_type_of_a_diagram_and_what_it_says_of_itself_describe_it() {
    let alt = |inside| labelled(inside).alt;
    assert_eq!(alt(""), "Diagram (flow)");
    // Only the SVG itself has the type.
    assert_eq!(alt("<g aria-roledescription=\"other\"/>"), "Diagram (flow)");
    assert_eq!(alt("<title id=\"other\">A</title>"), "Diagram (flow)");
    assert_eq!(alt("<title id=\"m-title\">A</title>"), "A");
    let both = "<title id=\"m-title\">A</title><desc id=\"m-desc\"><![CDATA[B < C]]></desc>";
    assert_eq!(alt(both), "A: B < C");
}

#[test]
fn text_stays_in_one_line() {
    let expected = "<text>a b c &lt; d</text>";
    assert!(svg("<text>a\nb\u{2029}c &lt; d</text>").contains(expected));
}

#[test]
fn sizes_are_of_the_usual_one() {
    assert!(svg("<text font-size=\"2em\">a</text>").contains("font-size=\"32\""));
}

#[test]
fn an_emoji_has_nothing_that_only_says_how_it_looks() {
    assert!(!svg("<text>a \u{2600}\u{fe0f}</text>").contains('\u{fe0f}'));
}

#[test]
fn parts_in_different_fonts_are_after_each_other() {
    let (a, smile) = (wide("a"), wide("😀"));
    let all = a + smile + a;
    let parts = [0.0, a, a + smile];
    let from = |start: f64| parts.map(|part| part + start);
    are_near(&places("<text>a😀a</text>"), &from(0.0));
    are_near(&places("<text x=\"100px\">a😀a</text>"), &from(100.0));
    let at = |anchor| {
        places(&format!(
            "<text x=\"100\" text-anchor=\"{anchor}\">a😀a</text>"
        ))
    };
    are_near(&at("start"), &from(100.0));
    are_near(&at("middle"), &from(100.0 - all / 2.0));
    are_near(&at("end"), &from(100.0 - all));
}

#[test]
fn space_between_letters_counts() {
    let (two, smile) = (wide("ab"), wide("😀"));
    let found = places("<text letter-spacing=\"3\">ab😀a</text>");
    are_near(&found, &[0.0, two + 6.0, two + 6.0 + smile + 3.0]);
}

#[test]
fn what_is_moved_moves_what_comes_after_it() {
    let (a, smile) = (wide("a"), wide("😀"));
    // The first part is moved by its own tag, and those after it by their places.
    let moved = [0.0, a + 7.0, a + 7.0 + smile];
    are_near(&places("<text dx=\"7\">a😀a</text>"), &moved);
    are_near(
        &places("<text dx=\"3\"><tspan dx=\"4px\">a😀a</tspan></text>"),
        &moved,
    );
    // A line that ends somewhere starts sooner by as much.
    let ended = places("<text x=\"100\" text-anchor=\"end\" dx=\"7\">a😀a</text>");
    let start = 100.0 - (a + smile + a + 7.0);
    are_near(&ended, &moved.map(|place| place + start));
    // That of a shadow is not one of the text after it.
    let shadow = "<feOffset dx=\"40\"/><text>a😀a</text>";
    are_near(&places(shadow), &[0.0, a, a + smile]);
}

#[test]
fn each_part_is_there_once_in_either_direction() {
    let svg = svg("<text>ab <tspan>שלום cd</tspan></text>");
    let count = |text| svg.matches(text).count();
    assert_eq!(["ab", "שלום", "cd"].map(count), [1, 1, 1], "{svg}");
}

#[test]
fn letters_of_another_style_have_its_width() {
    let style = |bold, italic| width("д", "Arimo", Style { bold, italic }) * 16.0;
    let after = |look: &str| places(&format!("<text {look}>д😀</text>"))[1];
    are_near(&[after("font-style=\"normal\"")], &[style(false, false)]);
    are_near(&[after("font-style=\"italic\"")], &[style(false, true)]);
    are_near(&[after("font-weight=\"600\"")], &[style(true, false)]);
    assert!((style(false, false) - style(false, true)).abs() > 0.1);
}

#[test]
fn parts_stay_in_their_own_piece_of_a_later_line() {
    let lines = "<text><tspan x=\"0\">a</tspan><tspan x=\"0\" fill=\"red\">b😀</tspan></text>";
    let svg = svg(lines);
    // Only the second has parts, as the first needs no other font.
    assert!(svg.contains("<tspan x=\"0\">a</tspan>"), "{svg}");
    assert!(svg.contains("fill=\"red\"><tspan x=\"0.000\""), "{svg}");
}

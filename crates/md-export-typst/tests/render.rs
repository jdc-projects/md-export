//! Runs the program as md-export does.

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use image::{GrayImage, Luma};
use serde_json::{Value, json};

fn run(request: &Value) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_md-export-typst"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(request.to_string().as_bytes()).unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

fn answer(request: &Value) -> Value {
    let output = run(request);
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(answer["contract"], 1);
    answer
}

fn request(children: &Value) -> Value {
    json!({
        "contract": 1,
        "kind": "render",
        "date": "2026-01-31T09:00:00Z",
        "format": "pdf",
        "options": { "paper": "a4", "margin": "20mm", "font": "Libertinus Serif",
            "font_size": "11pt", "page_numbers": true, "code_theme": "light", "contents_depth": 3 },
        "document": { "type": "root", "children": children },
        "metadata": { "title": null, "authors": [], "lang": null },
        "assets": {},
    })
}

fn svg(data: &str) -> Value {
    json!({ "type": "image/svg+xml", "data": BASE64_STANDARD.encode(data) })
}

/// Nodes and assets that only transforms make, so no Markdown can test them.
#[test]
fn draws_boxes_and_images_in_lines() {
    let text = |value: &str| json!({ "type": "text", "value": value });
    let paragraph = |children: Value| json!({ "type": "paragraph", "children": children });
    let boxed = |name: &str, title: &str| {
        json!({ "type": "containerDirective", "name": name, "attributes": { "title": title },
            "children": [paragraph(json!([text("Inside")]))] })
    };
    let image = json!({ "type": "image", "url": "asset:formula", "alt": "x" });
    let mut request = request(&json!([
        boxed("note", "Note"), boxed("tip", "Tip"), boxed("important", "Important"),
        boxed("warning", "Warning"), boxed("caution", "Caution"), boxed("other", "Other"),
        { "type": "containerDirective", "name": "note", "attributes": {}, "children": [] },
        paragraph(json!([text("A formula "), image, text(" in a line")])),
        paragraph(json!([image])),
    ]));
    request["assets"]["formula"] = svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><path d="M0 0H40V20H0Z"/><path d="M0 20H40V30H0Z" fill="red"/></svg>"#,
    );
    let mut draw = |height: f64, depth: f64| {
        request["assets"]["formula"]["inline"] = json!({ "height": height, "depth": depth });
        let answer = answer(&request);
        assert_eq!(answer["errors"], json!([]));
        assert_eq!(answer["warnings"], json!([]));
        BASE64_STANDARD
            .decode(answer["output"].as_str().unwrap())
            .unwrap()
    };
    let pdf = draw(1.5, 0.5);
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    for title in ["Note", "Tip", "Important", "Warning", "Caution", "Other"] {
        assert!(text.contains(title), "{title}: {text}");
    }
    assert_eq!(text.matches("Inside").count(), 6, "{text}");

    for (height, depth) in [(1.0, 0.5), (1.5, 0.0)] {
        assert_ne!(draw(height, depth), pdf, "{height} {depth} changes nothing");
    }
}

#[test]
fn checks_its_options() {
    for (option, value, expected) in [
        ("paper", "a99", "unknown paper"),
        ("margin", "20", "\"20\" is not a length"),
        ("margin", "infmm", "\"infmm\" is not a length"),
        ("margin", "-1mm", "must not be negative"),
        ("margin", "4.9mm", "needs 5mm for page numbers"),
        ("margin", "101mm", "\"101mm\" does not leave 10mm"),
        ("font", "No Such Font", "no font named"),
        ("font_size", "0.5pt", "must be from 1pt"),
        ("font_size", "101pt", "must be from 1pt"),
        ("code_theme", "blue", "must be \"light\" or \"dark\""),
    ] {
        let mut request = request(&json!([]));
        request["options"][option] = value.into();
        let answer = answer(&request);
        let errors = answer["errors"].as_array().unwrap();
        assert_eq!(errors.len(), 1, "{option} {value}: {errors:?}");
        assert_eq!(errors[0]["option"], option);
        let message = errors[0]["message"].as_str().unwrap();
        assert!(message.starts_with(expected), "{option} {value}: {message}");
    }
}

#[test]
fn accepts_other_ways_to_write_options() {
    let mut request = request(&json!([]));
    for (option, value) in [
        ("paper", "US-Letter"),
        ("margin", "0.5 in"),
        ("font", "arimo"),
        ("font_size", "0.5cm"),
        ("code_theme", "dark"),
    ] {
        request["options"][option] = value.into();
    }
    let answer = answer(&request);
    assert_eq!(answer["errors"], json!([]));
    assert_eq!(answer["warnings"], json!([]));
}

#[test]
fn a_crash_is_one_line_and_a_failure() {
    let mut request = request(&json!([
        { "type": "paragraph", "children": [{ "type": "image", "url": "asset:a", "alt": "" }] },
    ]));
    // Typst's SVG library cannot draw this emoji after text.
    request["assets"]["a"] = svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 40"><text x="5" y="20" font-size="14"><tspan font-family="Arimo">abc </tspan><tspan font-family="Noto Color Emoji">👩‍🚀</tspan></text></svg>"#,
    );
    let output = run(&request);
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{log}");
    assert_eq!(output.stdout, b"");
    assert!(log.starts_with("crashed: "), "{log}");
    assert_eq!(log.lines().count(), 1, "{log}");
}

/// As a PNG in one piece, whose text and pictures start on a whole pixel.
fn image_of(children: &Value, assets: Value, scale: f64) -> GrayImage {
    let mut request = request(children);
    request["format"] = "png".into();
    request["options"]["margin"] = "15pt".into();
    request["options"]["scale"] = scale.into();
    request["options"]["pages"] = "together".into();
    request["assets"] = assets;
    let answer = answer(&request);
    assert_eq!(answer["errors"], json!([]));
    let file = BASE64_STANDARD.decode(answer["output"].as_str().unwrap());
    image::load_from_memory(&file.unwrap())
        .unwrap()
        .into_luma8()
}

/// How dark each row is in total, in pixels.
fn darkness(image: &GrayImage) -> Vec<f64> {
    let row = |pixels: image::buffer::Pixels<'_, Luma<u8>>| {
        pixels
            .map(|pixel| 1.0 - f64::from(pixel.0[0]) / 255.0)
            .sum()
    };
    image.rows().map(row).collect()
}

/// Its black lines are a pixel apart, so one that is left out, repeated or between two shows.
#[test]
fn a_picture_in_an_image_has_all_of_its_pixels() {
    for (width, height, scale) in [
        (100.4, 50.4, 1.0),
        (333.3, 47.1, 2.0),
        (61.7, 300.9, 1.5),
        (10.6, 300.0, 1.0),
        (240.0, 120.0, 1.0),
    ] {
        let lines: String = (0..)
            .step_by(2)
            .map(|line| f64::from(line) / scale)
            .take_while(|top| *top < height)
            .flat_map(|top| {
                [
                    "M0 ".into(),
                    top.to_string(),
                    format!("h{width}v{}H0Z", 1.0 / scale),
                ]
            })
            .collect();
        let picture = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}'><path d='{lines}'/></svg>"
        );
        let image = image_of(
            &json!([{ "type": "paragraph", "children": [{ "type": "image", "url": "asset:lines", "alt": "" }] }]),
            json!({ "lines": svg(&picture) }),
            scale,
        );
        let left = image
            .enumerate_pixels()
            .find(|(.., pixel)| pixel.0[0] < 255);
        let middle = left.unwrap().0 + 5;
        let column = (0..image.height()).map(|y| image.get_pixel(middle, y).0[0]);
        let drawn: Vec<_> = column.skip_while(|light| *light == 255).collect();
        // The last may be a part of one.
        for (row, light) in (1..).map(f64::from).zip(&drawn) {
            let expected = if row % 2.0 > 0.5 && row <= height * scale {
                0
            } else {
                255
            };
            let is_part = row.ceil() > height * scale && row < height * scale + 1.0;
            assert!(
                is_part || *light == expected,
                "{light} in row {row} of {width} by {height}"
            );
        }
    }
}

#[test]
fn formulas_in_an_image_are_where_the_text_is() {
    let heights = [0.61, 0.8, 1.03, 1.37, 1.55];
    let inline = |height: &f64| {
        let mut asset = svg(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><path d='M0 0h9v9H0Z'/></svg>",
        );
        asset["inline"] = json!({ "height": height, "depth": 0 });
        asset
    };
    for scale in [0.5, 1.0, 1.5, 2.0] {
        let bottoms = heights.map(|height| {
            let image = image_of(
                &json!([
                    { "type": "paragraph", "children": [
                        { "type": "image", "url": "asset:tall", "alt": "" },
                        { "type": "image", "url": "asset:black", "alt": "" },
                    ] },
                ]),
                json!({ "black": inline(&height), "tall": inline(&1.7) }),
                scale,
            );
            // The width of the tall one is the same each time.
            let rows = darkness(&image);
            let last = rows.iter().rposition(|dark| *dark > 0.0).unwrap();
            (last, rows[last] / rows[last - 1])
        });
        for bottom in bottoms {
            assert_eq!(bottom.0, bottoms[0].0, "at {scale}: {bottoms:?}");
            assert!(
                (bottom.1 - bottoms[0].1).abs() < 0.05,
                "at {scale}: {bottoms:?}"
            );
        }
    }
}

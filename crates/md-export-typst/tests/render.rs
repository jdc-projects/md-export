//! Runs the program as md-export does.

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use image::{GrayImage, ImageFormat, Luma, RgbImage};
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
    let change = |request: &mut Value| {
        request["options"]["margin"] = "15pt".into();
        request["options"]["scale"] = scale.into();
        request["assets"] = assets;
    };
    let file = png_of(children, change);
    image::load_from_memory(&file).unwrap().into_luma8()
}

/// As the file, with a pixel for each point unless `change` says otherwise.
fn png_of(children: &Value, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut request = request(children);
    request["format"] = "png".into();
    request["options"]["scale"] = 0.75.into();
    request["options"]["pages"] = "together".into();
    change(&mut request);
    let answer = answer(&request);
    assert_eq!(answer["errors"], json!([]));
    let file = answer["pages"][0].as_str().or(answer["output"].as_str());
    BASE64_STANDARD.decode(file.unwrap()).unwrap()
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

fn png(image: &GrayImage) -> Value {
    let mut file = std::io::Cursor::new(vec![]);
    image.write_to(&mut file, ImageFormat::Png).unwrap();
    json!({ "type": "image/png", "data": BASE64_STANDARD.encode(file.into_inner()) })
}

/// A page with only this picture, as wide as so many points, which here are pixels.
fn alone(asset: Value, width: f64, margin: f64) -> GrayImage {
    let image =
        json!({ "type": "image", "url": "asset:a", "alt": "", "data": { "width": width / 0.75 } });
    let file = png_of(
        &json!([{ "type": "paragraph", "children": [image] }]),
        |request| {
            request["assets"]["a"] = asset;
            request["options"]["margin"] = format!("{margin}pt").into();
        },
    );
    image::load_from_memory(&file).unwrap().into_luma8()
}

/// The first column and row that are not white, and those after the last.
fn edges(image: &GrayImage) -> [u32; 4] {
    let inked = || {
        let pixels = image.enumerate_pixels();
        pixels.filter(|(.., pixel)| pixel.0[0] < 255)
    };
    [
        inked().map(|(x, ..)| x).min().unwrap(),
        inked().map(|(_, y, _)| y).min().unwrap(),
        inked().map(|(x, ..)| x).max().unwrap() + 1,
        inked().map(|(_, y, _)| y).max().unwrap() + 1,
    ]
}

const BLACK: Luma<u8> = Luma([0]);
const GREY: Luma<u8> = Luma([100]);

/// A photo between two pixels would be blurred, and one with a row too many would lose one.
#[test]
fn a_photo_is_on_whole_pixels() {
    // Typst would make one row more of some of these, by its rounding.
    for (columns, rows) in [
        (1, 1),
        (1, 61),
        (3, 59),
        (7, 23),
        (13, 11),
        (40, 2),
        (30, 30),
        (14, 46),
    ] {
        for (margin, start) in [(15.0, 15), (15.3, 15), (15.7, 16)] {
            // Every row differs from those beside it.
            let photo = GrayImage::from_fn(columns, rows, |_, y| [BLACK, GREY][y as usize % 2]);
            let image = alone(png(&photo), columns.into(), margin);
            let what = format!("{columns} by {rows} at {margin}");
            assert_eq!(
                edges(&image),
                [start, start, start + columns, start + rows],
                "{what}"
            );
            let is_same = photo
                .enumerate_pixels()
                .all(|(x, y, pixel)| image.get_pixel(start + x, start + y) == pixel);
            assert!(is_same, "{what}");
        }
    }
    // Less than one pixel.
    let photo = GrayImage::from_pixel(9, 9, Luma([0]));
    let image = alone(png(&photo), 0.3, 15.1);
    assert_eq!(edges(&image), [15, 15, 16, 16]);
    assert_eq!(image.get_pixel(15, 15).0[0], 0);
}

/// The filter for larger ones looks at fewer pixels around each, as the other would draw waves beside an edge.
#[test]
fn an_enlarged_photo_has_no_waves() {
    let photo = GrayImage::from_fn(12, 12, |x, _| Luma([if x < 6 { 60 } else { 180 }]));
    let image = alone(png(&photo), 96.0, 15.0);
    let row: Vec<_> = (15..111).map(|x| image.get_pixel(x, 60).0[0]).collect();
    assert!(row[..31].iter().all(|light| *light == 60), "{row:?}");
    assert!(row[65..].iter().all(|light| *light == 180), "{row:?}");
}

/// What is as low as a formula is where the text around it is. Others have clear edges.
#[test]
fn only_a_low_drawing_is_between_pixels() {
    for (height, is_between) in [(20, true), (47, true), (48, false), (60, false)] {
        let drawing = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{height}' height='{height}'><path d='M0 0h{height}v{height}H0Z'/></svg>"
        );
        let image = alone(svg(&drawing), height.into(), 15.4);
        let light = image.get_pixel(15, 30).0[0];
        // Only some of this column is under the drawing.
        assert_eq!((60..200).contains(&light), is_between, "{height}: {light}");
        assert!(is_between || light == 0, "{height}: {light}");
        assert_eq!(image.get_pixel(14, 30).0[0], 255, "{height}");
        assert_eq!(image.get_pixel(16, 30).0[0], 0, "{height}");
    }
}

#[test]
fn emoji_are_beside_each_other() {
    let of = |text: &str| {
        let line =
            json!([{ "type": "paragraph", "children": [{ "type": "text", "value": text }] }]);
        let image = image_of(&line, json!({}), 3.0);
        let ink: f64 = darkness(&image).iter().sum();
        (edges(&image), ink)
    };
    let ([left, top, right, bottom], ink) = of("\u{1f600}");
    let (three, ink_of_three) = of("\u{1f600}\u{1f600}\u{1f600}");
    assert!(
        (ink_of_three / ink - 3.0).abs() < 0.03,
        "{ink} {ink_of_three}"
    );
    assert_eq!([three[0], three[1], three[3]], [left, top, bottom]);
    let wide = three[2] - three[0];
    assert!(
        (3 * (right - left)..4 * (right - left)).contains(&wide),
        "{wide}"
    );
}

#[test]
fn emoji_are_as_high_as_letters() {
    let of = |text: &str| {
        let children = json!([{ "type": "text", "value": text }]);
        let children = json!([{ "type": "paragraph", "children": children }]);
        edges(&image_of(&children, json!({}), 3.0))
    };
    let [_, top, _, bottom] = of("H");
    let [_, top_of_emoji, _, bottom_of_emoji] = of("H\u{1f600}");
    // It is taller, but by less than half to each side.
    let most = (bottom - top) / 2;
    assert!(top.abs_diff(top_of_emoji) < most && bottom.abs_diff(bottom_of_emoji) < most);
}

/// Each fits in a line, but not both.
#[test]
fn words_around_a_picture_are_two() {
    let word = json!({ "type": "text", "value": "W".repeat(13) });
    let picture = json!({ "type": "image", "url": "asset:a", "alt": "" });
    let second_line = |children: Value| {
        let children = json!([{ "type": "paragraph", "children": children }]);
        let file = png_of(&children, |request| {
            on_small_paper(request);
            request["assets"]["a"] = png(&GrayImage::from_pixel(2, 2, BLACK));
        });
        let image = image::load_from_memory(&file).unwrap().into_luma8();
        let under = image::imageops::crop_imm(&image, 0, 44, image.width(), image.height() - 44);
        edges(&under.to_image())
    };
    let apart = json!([word, { "type": "break" }, word]);
    assert_eq!(
        second_line(json!([word, picture, word])),
        second_line(apart)
    );
}

/// Or else programs show it at another size.
#[test]
fn an_image_says_how_many_pixels_are_in_a_metre() {
    for (scale, expected) in [(0.75, 2835_u32), (1.5, 5669)] {
        let file = png_of(&json!([]), |request| {
            request["options"]["scale"] = scale.into();
        });
        let at = file.windows(4).position(|name| name == b"pHYs").unwrap() + 4;
        let expected = [expected.to_be_bytes(), expected.to_be_bytes()].concat();
        assert_eq!(file[at..at + 8], expected, "{scale}");
        assert_eq!(file[at + 8], 1);
    }
}

/// Typst ends a line at more characters than others. What is after one has its own colour.
#[test]
fn code_keeps_its_colours_after_an_odd_end_of_a_line() {
    let code = json!([{ "type": "code", "value": "ab\u{2028}cd", "data": { "lines": [[
        { "text": "ab\u{2028}", "colour": 0 }, { "text": "cd", "colour": 1 },
    ]] } }]);
    let file = png_of(&code, |request| {
        request["code_colours"] = json!(["#0000ff", "#ff0000"]);
        request["options"]["scale"] = 3.into();
    });
    let image: RgbImage = image::load_from_memory(&file).unwrap().into_rgb8();
    let has = |is: fn(&[u8; 3]) -> bool| image.pixels().any(|pixel| is(&pixel.0));
    assert!(has(|[red, _, blue]| *red < 60 && *blue > 200), "no blue");
    assert!(has(|[red, _, blue]| *red > 200 && *blue < 60), "no red");
}

/// The first row of the page under a header with so many words.
fn start_under(words: usize) -> u32 {
    let text = json!([{ "type": "paragraph", "children": [{ "type": "text", "value": "Text" }] }]);
    let file = png_of(&text, |request| {
        request["options"]["margin"] = "5mm".into();
        request["options"]["page_numbers"] = false.into();
        request["options"]["pages"] = "separate".into();
        request["header"] = json!({ "left": [{ "text": "word ".repeat(words) }], "size": 1.0 });
    });
    let image = image::load_from_memory(&file).unwrap().into_luma8();
    // Under the header, which is in the margin.
    let inked = |y: &u32| (0..image.width()).any(|x| image.get_pixel(x, *y).0[0] < 200);
    let rows: Vec<_> = (1..image.height()).filter(inked).collect();
    let mut starts = rows.iter().filter(|y| !inked(&(**y - 1)));
    *starts.next_back().unwrap()
}

/// It takes two lines, which would otherwise be over the text.
#[test]
fn a_long_header_has_more_room() {
    assert_eq!(start_under(2), start_under(20));
    assert!(start_under(40) > start_under(20));
}

fn with_indent(indent: Option<f64>) -> Vec<u8> {
    let text = json!([{ "type": "text", "value": "Some text" }]);
    let children = json!([{ "type": "paragraph", "children": text }]);
    png_of(&children, |request| {
        // A line of 238pt.
        request["options"]["paper"] = "a6".into();
        request["options"]["margin"] = "30pt".into();
        if let Some(indent) = indent {
            request["design"] = json!({ "body": { "indent": indent } });
        }
    })
}

#[test]
fn text_has_no_indent_that_leaves_too_little_of_a_line() {
    let without = with_indent(None);
    // 22pt and 44pt.
    assert!(with_indent(Some(2.0)) != without, "no indent");
    assert!(with_indent(Some(4.0)) == without, "an indent");
}

/// Where the ink ends to the right on a small page whose text ends at 268, for a word of each length.
fn no_word_goes_too_far(node: impl Fn(Value) -> Value) {
    for letters in (6..36).step_by(2) {
        let word = json!([{ "type": "text", "value": "W".repeat(letters) }]);
        let file = png_of(&json!([node(word)]), on_small_paper);
        let image = image::load_from_memory(&file).unwrap().into_luma8();
        let [.., right, _] = edges(&image);
        assert!(right <= 269, "{letters} letters end at {right}");
    }
}

fn on_small_paper(request: &mut Value) {
    request["options"]["paper"] = "a6".into();
    request["options"]["margin"] = "30pt".into();
    request["options"]["page_numbers"] = false.into();
}

#[test]
fn a_long_word_breaks_where_its_line_ends() {
    let paragraph = |children| json!({ "type": "paragraph", "children": children });
    let item = |checked: Value, children| json!({ "type": "listItem", "spread": false, "checked": checked, "children": [paragraph(children)] });
    let list = |start: Value, item: Value| json!({ "type": "list", "ordered": !start.is_null(), "start": start, "spread": false, "children": [item] });
    no_word_goes_too_far(paragraph);
    no_word_goes_too_far(|word| {
        let mut text = word;
        text[0]["data"] = json!({ "look": { "size": 2.0 } });
        paragraph(text)
    });
    no_word_goes_too_far(|word| list(Value::Null, item(true.into(), word)));
    no_word_goes_too_far(|word| list(123_456_789.into(), item(Value::Null, word)));
}

#[test]
fn a_title_is_no_larger_than_suits_the_paper() {
    let title = |size: f64| {
        let text = json!([{ "type": "text", "value": "Title" }]);
        let heading =
            json!({ "type": "heading", "depth": 1, "data": { "id": "a" }, "children": text });
        png_of(&json!([heading]), |request| {
            on_small_paper(request);
            request["design"] = json!({ "headings": { "1": { "size": size } } });
        })
    };
    assert!(title(1.5) != title(2.0), "not as the design says");
    assert!(
        title(4.0) == title(6.0),
        "larger than a small page has room for"
    );
}

/// The first rows of its lines, of which none has a letter that is taller than the others.
fn starts(children: &Value) -> Vec<u32> {
    let file = png_of(children, on_small_paper);
    let image = image::load_from_memory(&file).unwrap().into_luma8();
    let inked = |y: &u32| (0..image.width()).any(|x| image.get_pixel(x, *y).0[0] < 200);
    let rows = (1..image.height()).filter(inked);
    rows.filter(|y| !inked(&(y - 1))).collect()
}

#[test]
fn a_list_without_markers_is_apart_from_the_text_before() {
    let paragraph =
        json!({ "type": "paragraph", "children": [{ "type": "text", "value": "xxx" }] });
    let item = json!({ "type": "listItem", "spread": false, "children": [paragraph] });
    let list = json!({ "type": "list", "ordered": false, "spread": false, "data": { "marker": "" }, "children": [item, item] });
    // As far as another paragraph is.
    let of_paragraphs = starts(&json!([paragraph, paragraph]));
    assert_eq!(starts(&json!([paragraph, list]))[..2], of_paragraphs);
}

//! Runs the program as md-export does.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};

fn answers(requests: &[Value]) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_md-export-html"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for request in requests {
        writeln!(stdin, "{request}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    text.lines().map(str::to_owned).collect()
}

fn request(text: &str) -> Value {
    json!({
        "contract": 1,
        "kind": "render",
        "date": "2026-01-31T09:00:00Z",
        "format": "html",
        "options": { "theme": "auto", "font": "system-ui", "width": "48rem", "contents": false, "contents_depth": 3 },
        "document": { "type": "root", "children": [
            { "type": "heading", "depth": 1, "children": [{ "type": "text", "value": text }] }
        ] },
        "metadata": { "title": null, "authors": [], "lang": null },
        "assets": {},
    })
}

#[test]
fn answers_one_document_after_another() {
    let requests = [request("First"), request("Second"), request("First")];
    let answers = answers(&requests);
    assert_eq!(answers.len(), 3);
    assert!(answers[0].contains(r#""errors":[]"#), "{}", answers[0]);
    assert_ne!(answers[0], answers[1]);
    assert_eq!(answers[0], answers[2]);
}

/// The page of a document with these nodes, which `change` can change further.
fn page(nodes: &Value, change: impl FnOnce(&mut Value)) -> String {
    let mut request = request("");
    request["document"]["children"] = nodes.clone();
    change(&mut request);
    let answer: Value = serde_json::from_str(&answers(&[request])[0]).unwrap();
    assert_eq!(answer["errors"], json!([]));
    let page = BASE64_STANDARD.decode(answer["output"].as_str().unwrap());
    String::from_utf8(page.unwrap()).unwrap()
}

fn text(text: &str) -> Value {
    json!({ "type": "paragraph", "children": [{ "type": "text", "value": text }] })
}

#[test]
fn only_what_is_marked_so_always_shows() {
    let folds = json!([{
        "type": "containerDirective", "name": "details", "attributes": {},
        "children": [text("First"), text("Second")],
        "data": { "role": "collapsible" },
    }]);
    let page = page(&folds, |_| {});
    assert!(
        page.contains("<details class=\"box\">\n<p>First</p>\n<p>Second</p>\n</details>"),
        "{page}"
    );
}

#[test]
fn a_second_paragraph_of_an_item_is_one() {
    let list = json!([{
        "type": "list", "ordered": false, "spread": false,
        "children": [{ "type": "listItem", "spread": false, "children": [text("First"), text("Second")] }],
    }]);
    let page = page(&list, |_| {});
    assert!(page.contains("<li>First\n<p>Second</p>\n</li>"), "{page}");
}

#[test]
fn text_in_a_picture_has_a_font_if_it_needs_one() {
    let image = json!([{ "type": "paragraph", "children": [
        { "type": "image", "url": "asset:a", "alt": "A" }, { "type": "image", "url": "asset:b", "alt": "B" },
    ] }]);
    let svg = |font: &str| {
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><text font-family=\"{font}\">A</text></svg>"
        );
        json!({ "type": "image/svg+xml", "data": BASE64_STANDARD.encode(svg) })
    };
    let page = page(&image, |request| {
        request["assets"] = json!({ "a": svg("Arimo"), "b": svg("serif") });
    });
    let pictures = page.split("data:image/svg+xml;base64,").skip(1);
    let has_font: Vec<_> = pictures
        .map(|part| BASE64_STANDARD.decode(part.split('"').next().unwrap()))
        .map(|svg| String::from_utf8(svg.unwrap()).unwrap())
        .map(|svg| svg.contains("<style>@font-face{font-family:Arimo;"))
        .collect();
    assert_eq!(has_font, [true, false]);
}

/// The styles of a font that the page brings, each as its weight.
fn weights(nodes: &Value) -> Vec<String> {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../md-export-text/fonts/Arimo-"
    );
    let font = |name: &str, weight: u16, style: &str| json!({ "family": "Own", "path": format!("{folder}{name}.ttf"), "weight": weight, "style": style, "licence": "OFL-1.1" });
    let page = page(nodes, |request| {
        request["options"]["font"] = "Own".into();
        request["fonts"] = json!([
            font("Regular", 400, "normal"),
            font("Bold", 700, "normal"),
            font("Italic", 400, "italic"),
            font("BoldItalic", 700, "italic"),
        ]);
    });
    let rules = page.split("@font-face{").skip(1);
    rules
        .map(|rule| {
            let weight = rule.split("font-weight:").nth(1).unwrap();
            let is_italic = rule.split("src:").next().unwrap().contains("italic");
            format!("{}{}", &weight[..3], if is_italic { " italic" } else { "" })
        })
        .collect()
}

#[test]
fn a_page_brings_each_style_that_it_shows() {
    let inside = |kind: &str, child: &Value| json!({ "type": kind, "children": [child] });
    let word = json!({ "type": "text", "value": "Word" });
    let twice = inside("strong", &inside("strong", &word));
    let both = inside("emphasis", &inside("strong", &word));
    for (node, expected) in [
        (&word, vec!["400"]),
        (&twice, vec!["400", "700"]),
        (
            &inside("emphasis", &inside("emphasis", &word)),
            vec!["400", "400 italic"],
        ),
        (&both, vec!["400", "700 italic"]),
    ] {
        assert_eq!(
            weights(&json!([inside("paragraph", node)])),
            expected,
            "{node}"
        );
    }
}

#[test]
fn a_link_can_be_as_long_as_word_allows() {
    let address = |length: usize| format!("https://a.example/{}", "a".repeat(length - 18));
    let link = |length: usize| {
        let word = json!({ "type": "text", "value": "Word" });
        let link = json!({ "type": "link", "url": address(length), "children": [word] });
        let page = page(
            &json!([{ "type": "paragraph", "children": [link] }]),
            |_| {},
        );
        page.contains("<a href=")
    };
    assert!(link(8000));
    assert!(!link(8001));
}

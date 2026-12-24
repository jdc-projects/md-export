use md_export_contract::{Asset, ImageFormat, Inline, Node};
use md_export_core::{Assets, Document, Metadata, render_pdf};
use serde_json::json;

/// Nodes and assets that only transforms make, so no Markdown can test them.
#[test]
fn draws_boxes_and_images_in_lines() {
    let image = json!({ "type": "image", "url": "asset:formula", "alt": "x" });
    let boxed = |name: &str, title: &str| {
        json!({ "type": "containerDirective", "name": name, "attributes": { "title": title },
            "children": [{ "type": "paragraph", "children": [{ "type": "text", "value": "Inside" }] }] })
    };
    let root: Node = serde_json::from_value(json!({ "type": "root", "children": [
        boxed("note", "Note"), boxed("tip", "Tip"), boxed("important", "Important"),
        boxed("warning", "Warning"), boxed("caution", "Caution"), boxed("other", "Other"),
        { "type": "containerDirective", "name": "note", "attributes": {}, "children": [] },
        { "type": "paragraph", "children": [{ "type": "text", "value": "A formula " }, image, { "type": "text", "value": " in a line" }] },
        { "type": "paragraph", "children": [image] },
    ]}))
    .unwrap();
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><path d="M0 0H40V20H0Z"/><path d="M0 20H40V30H0Z" fill="red"/></svg>"#;
    let formula = Asset {
        format: ImageFormat::Svg,
        data: svg.into(),
        inline: Some(Inline {
            height: 1.5,
            depth: 0.5,
        }),
    };
    let document = Document {
        root,
        metadata: Metadata::default(),
    };
    let options = json!({ "paper": "a4", "margin": "20mm", "font": "Libertinus Serif",
        "font_size": "11pt", "page_numbers": true, "code_theme": "light" });
    let draw = |formula: Asset| {
        let assets = Assets::from([("formula".into(), formula)]);
        let mut warnings = vec![];
        let date = "2026-01-31T09:00:00Z".parse().unwrap();
        let pdf = render_pdf(&document, &assets, date, &options, &mut warnings).unwrap();
        assert_eq!(warnings, []);
        pdf
    };
    let pdf = draw(formula.clone());
    let text = pdf_extract::extract_text_from_mem(&pdf).unwrap();
    for title in ["Note", "Tip", "Important", "Warning", "Caution", "Other"] {
        assert!(text.contains(title), "{title}: {text}");
    }
    assert_eq!(text.matches("Inside").count(), 6, "{text}");

    for (height, depth) in [(1.0, 0.5), (1.5, 0.0)] {
        let other = Asset {
            inline: Some(Inline { height, depth }),
            ..formula.clone()
        };
        assert_ne!(draw(other), pdf, "{height} {depth} changes nothing");
    }
}

mod typescript;

use std::{collections::BTreeMap, env, fs, path::Path};

use md_export_contract::{
    CONTRACT, Colour, Design, File, FontFile, FontStyle, Matched, Message, Metadata, Node,
    RenderRequest, RenderResponse, Request, Response, schemas,
};
use serde_json::{Value, json};

/// They are committed, so that a change to the contract shows in review.
#[test]
fn the_committed_schemas_are_current() {
    let current = schemas().map(|(name, schema)| {
        let text = serde_json::to_string_pretty(&schema).unwrap() + "\n";
        (format!("{name}.json"), text)
    });
    compare_or_replace("schemas", current.into());
}

/// Our own plugins are checked against these, so that a change to the contract that they do not follow is an error.
#[test]
fn the_committed_types_are_current() {
    let current =
        schemas().map(|(name, schema)| (format!("{name}.ts"), typescript::module(&schema)));
    compare_or_replace("types", current.into());
}

/// `current` has every file of this version's folder, so that one which is no longer made is noticed too.
fn compare_or_replace(folder: &str, current: BTreeMap<String, String>) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("{folder}/{CONTRACT}"));
    if env::var_os("MD_EXPORT_APPROVE").is_some() {
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        for (name, text) in &current {
            fs::write(folder.join(name), text).unwrap();
        }
    }
    let files = fs::read_dir(&folder).unwrap().map(|file| {
        let name = file.unwrap().file_name().into_string().unwrap();
        let text = fs::read_to_string(folder.join(&name)).unwrap();
        (name, text.replace("\r\n", "\n"))
    });
    let mut committed: BTreeMap<_, _> = files.collect();
    for (name, text) in current {
        let is_current = committed.remove(&name) == Some(text);
        let path = folder.join(name);
        assert!(
            is_current,
            "{} is out of date; run `mise run approve`",
            path.display()
        );
    }
    let left: Vec<_> = committed.keys().collect();
    assert!(
        left.is_empty(),
        "{left:?} in {} should not be there; run `mise run approve`",
        folder.display()
    );
}

fn is_valid(name: &str, value: &Value) -> bool {
    let (_, schema) = schemas()
        .into_iter()
        .find(|(known, _)| *known == name)
        .unwrap();
    jsonschema::validator_for(&schema).unwrap().is_valid(value)
}

fn everything() -> Node {
    let text = json!({"type": "text", "value": "a"});
    let paragraph = json!({"type": "paragraph", "children": [
        text, {"type": "break"}, {"type": "inlineMath", "value": "a"},
        {"type": "image", "url": "asset:a", "title": null, "alt": "b"},
        {"type": "image", "url": "asset:a", "data": {"width": 1.5, "height": 2.0}},
        {"type": "image", "url": "asset:a", "data": {"width": {"percent": 50.0}}},
        {"type": "footnoteReference", "identifier": "a"},
    ]});
    let cell = json!({"type": "tableCell", "children": [text]});
    let value = json!({
        "type": "root",
        "children": [
            paragraph,
            {"type": "heading", "depth": 6, "children": [text], "data": {"names": ["a b"]}},
            {"type": "list", "ordered": true, "start": 1, "spread": false, "children": [
                {"type": "listItem", "checked": true, "children": [paragraph]},
            ]},
            {"type": "table", "align": ["left", null], "children": [
                {"type": "tableRow", "children": [cell, cell]},
            ], "data": {"headless": true, "align": "center"}},
            {"type": "containerDirective", "name": "details", "attributes": {"open": true}, "children": [
                {"type": "paragraph", "data": {"directiveLabel": true}, "children": [
                    {"type": "text", "value": "a", "data": {"style": ["sub", "sup", "kbd", "mark"]}},
                ]},
            ]},
            {"type": "containerDirective", "name": "note", "attributes": {"title": "a"}, "children": []},
            {"type": "code", "lang": "a", "meta": null, "value": "b", "data": {
                "endNames": ["c"],
                "lines": [[{"text": "b", "colour": 0, "bold": true, "italic": true, "underline": true}, {"text": "c"}], []],
            }},
        ],
        "position": {"start": {"line": 1, "column": 1}, "end": {"line": 2, "column": 1}},
        "data": {"file": "a.md"},
    });
    serde_json::from_value(value).unwrap()
}

#[test]
fn what_the_core_sends_is_valid() {
    let files = [
        (
            "a",
            File {
                mdast: Some(everything()),
                ..File::default()
            },
        ),
        (
            "b",
            File {
                error: Some("not found".into()),
                ..File::default()
            },
        ),
    ];
    let request = Request {
        date: "2026-01-31T09:00:00Z".into(),
        options: json!({"a": 1}),
        nodes: vec![Matched {
            id: "n1".into(),
            node: everything(),
        }],
        files: files.map(|(path, file)| (path.into(), file)).into(),
        design: Some(Design::default()),
    };
    let transform = json!(Message {
        contract: CONTRACT,
        kind: "transform",
        request
    });
    assert!(is_valid("transform-request", &transform));
    let request = RenderRequest {
        date: "2026-01-31T09:00:00Z".into(),
        format: "pdf".into(),
        options: json!({}),
        document: everything(),
        parts: vec![0],
        code_colours: vec![Colour::One("#c12b3a".to_owned().try_into().unwrap())],
        metadata: Metadata::default(),
        assets: BTreeMap::new(),
        fonts: vec![FontFile {
            family: "Inter".into(),
            weight: 400,
            style: FontStyle::Normal,
            licence: Some("OFL-1.1".into()),
            path: Some("/fonts/inter/400-normal.ttf".into()),
        }],
        header: None,
        footer: None,
        design: Some(Design::default()),
    };
    let render = json!(Message {
        contract: CONTRACT,
        kind: "render",
        request
    });
    assert!(is_valid("render-request", &render));
    assert!(!is_valid("render-request", &transform));
}

/// The schemas and the core must refuse the same answers.
#[test]
fn an_answer_is_valid_if_the_core_can_read_it() {
    let node =
        |node: Value| json!({"contract": 1, "replacements": [{"id": "n1", "nodes": [node]}]});
    for (answer, expected) in [
        (json!({"contract": 1}), true),
        (json!({}), false),
        (
            json!({"contract": 1, "needs": [{"path": "a", "as": "mdast"}]}),
            true,
        ),
        (
            json!({"contract": 1, "needs": [{"path": "a", "as": "yaml"}]}),
            false,
        ),
        (
            json!({"contract": 1, "errors": [{"id": "n1", "message": "a", "line": 2}]}),
            true,
        ),
        (json!({"contract": 1, "errors": [{"id": "n1"}]}), false),
        (node(json!({"type": "list", "children": []})), true),
        (
            node(json!({"type": "break", "data": {"hName": "br"}})),
            true,
        ),
        (node(json!({"type": "mystery"})), false),
        (node(json!({"type": "text"})), false),
    ] {
        assert_eq!(
            is_valid("transform-response", &answer),
            expected,
            "{answer}"
        );
        let read = serde_json::from_value::<Response>(answer.clone());
        assert_eq!(read.is_ok(), expected, "{answer}");
    }
    for (answer, expected) in [
        (json!({"contract": 1, "output": "AAAA"}), true),
        (json!({"contract": 1, "output": [1]}), false),
        (json!({"output": "AAAA"}), false),
    ] {
        assert_eq!(is_valid("render-response", &answer), expected, "{answer}");
        assert_eq!(
            serde_json::from_value::<RenderResponse>(answer).is_ok(),
            expected
        );
    }
}

#[test]
fn a_manifest_leaves_out_what_it_does_not_set() {
    let start = json!({"contract": 1, "name": "a", "kind": "transform", "command": ["a"]});
    let is_right = |changes: Value| {
        let mut manifest = start.clone();
        let changes = changes.as_object().unwrap().clone();
        manifest.as_object_mut().unwrap().extend(changes);
        is_valid("manifest", &manifest)
    };
    for right in [
        json!({"match": [{"type": "code", "lang": "a"}, {"type": "root"}], "syntax": ["math"]}),
        json!({"format": "pdf2", "sample": "a.md", "timeout": "5m", "runtime": "bun", "main": "a"}),
        json!({"defaults": {"a": {"b": null}}, "required": ["c"], "priority": -1}),
    ] {
        assert!(is_right(right.clone()), "{right}");
    }
    for wrong in [
        json!({"sample": null}),
        json!({"runtime": null}),
        json!({"match": [{"type": "code", "lang": null}]}),
        json!({"match": [{"type": "mystery"}]}),
        json!({"format": "PDF"}),
        json!({"contract": 2}),
        json!({"other": 1}),
    ] {
        assert!(!is_right(wrong.clone()), "{wrong}");
    }
}

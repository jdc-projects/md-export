//! Runs the program as md-export does.

use std::{
    io::Write,
    process::{Command, Stdio},
};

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

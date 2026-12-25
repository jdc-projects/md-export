use md_export_contract::{Kind, Syntax};
use md_export_core::{Document, Metadata, parse};

const MAX_DEPTH: usize = 28;

fn read(markdown: &str) -> (Document, Vec<String>) {
    let mut warnings = vec![];
    let document = parse(markdown, &[], &mut warnings).unwrap();
    let lines = warnings.iter().map(ToString::to_string).collect();
    (document, lines)
}

#[test]
fn front_matter_becomes_metadata() {
    for (yaml, date) in [
        ("2026-01-31", "2026-01-31T00:00:00Z"),
        ("2026-01-31T09:30:00", "2026-01-31T09:30:00Z"),
        ("2026-01-31T09:30:00+02:00", "2026-01-31T07:30:00Z"),
    ] {
        let text = format!(
            "---\ntitle: A\nauthor: [B, C]\ndate: {yaml}\nlang: en-GB\nother: 1\n---\n\nHi"
        );
        let (document, warnings) = read(&text);
        assert_eq!(document.metadata.date.unwrap().to_string(), date);
        assert_eq!(document.metadata.title.as_deref(), Some("A"));
        assert_eq!(document.metadata.authors, ["B", "C"]);
        assert_eq!(document.metadata.lang.as_deref(), Some("en-GB"));
        assert_eq!(document.root.children().len(), 1);
        assert_eq!(warnings, Vec::<String>::new());
    }
    assert_eq!(read("---\nauthor: B\n---\n").0.metadata.authors, ["B"]);
    assert_eq!(read("---\n---\n\nHi").0.metadata, Metadata::default());
}

#[test]
fn bad_front_matter_is_an_error() {
    for yaml in ["title: [", "title: {a: 1}"] {
        let error = parse(&format!("---\n{yaml}\n---\n"), &[], &mut vec![]).unwrap_err();
        assert!(
            error.to_string().starts_with("line 2: front matter"),
            "{error}"
        );
    }
}

#[test]
fn html_is_left_out_with_a_warning_unless_harmless() {
    let (document, warnings) =
        read("a<br>b<BR />c <!-- note --> <b>d</b>\n\n<!-- a\nb -->\n\n<div>\nx\n</div>\n");
    let breaks = document.root.children()[0]
        .children()
        .iter()
        .filter(|node| node.kind == Kind::Break);
    assert_eq!(breaks.count(), 2);
    assert_eq!(
        warnings,
        [
            "line 1: HTML is left out: <b>",
            "line 1: HTML is left out: </b>",
            "line 6: HTML is left out: <div>",
        ]
    );
    let (_, warnings) = read("<!-- a --><script>x</script><!-- b -->\n");
    assert_eq!(warnings.len(), 1);
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    for text in [
        ">".repeat(50_000) + "a",
        format!("ok\n\n{}a", "> ".repeat(MAX_DEPTH + 1)),
    ] {
        let error = parse(&text, &[], &mut vec![]).unwrap_err();
        assert!(error.to_string().contains("nested more than"), "{error}");
    }
}

#[test]
fn lines_and_soft_breaks_are_kept() {
    let (document, _) = read("# é *b*\n\none\ntwo\n");
    let paragraph = &document.root.children()[1];
    assert_eq!(paragraph.position.unwrap().start.line, 3);
    assert!(matches!(&paragraph.children()[0].kind, Kind::Text { value } if value == "one\ntwo"));
}

#[test]
fn maths_is_only_read_when_asked_for() {
    let text = "a $b$ $$c$$\n\n$$d$$\n\n$$\ne\n\nf\n$$\n\n`$g$` \\$h$\n";
    let mut warnings = vec![];
    let mut found = vec![];
    let maths = parse(text, &[Syntax::Math], &mut warnings).unwrap();
    let mut pending = vec![&maths.root];
    while let Some(node) = pending.pop() {
        if let Kind::Math { value } | Kind::InlineMath { value } = &node.kind {
            found.push(format!("{} {value}", node.kind.name()));
        }
        pending.extend(node.children().iter().rev());
    }
    assert_eq!(
        found,
        ["inlineMath b", "inlineMath c", "math d", "math e\n\nf"]
    );
    assert_eq!(warnings, []);
    let plain = serde_json::to_string(&read(text).0.root).unwrap();
    assert!(
        plain.contains("a $b$ $$c$$") && !plain.contains("ath\""),
        "{plain}"
    );

    parse("a\n\n$$\nb\n", &[Syntax::Math], &mut warnings).unwrap();
    assert_eq!(
        warnings[0].to_string(),
        "line 3: `$$` without another to end it"
    );
}

#[test]
fn a_reference_without_its_footnote_is_text() {
    let tree = serde_json::to_string(&read("a[^b]\n").0.root).unwrap();
    assert!(!tree.contains("footnoteReference"), "{tree}");
}

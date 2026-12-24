use std::cell::RefCell;

use jiff::Timestamp;
use md_export_contract::{
    Asset, ImageFormat, Kind, Match, Node, Problem, Replacement, Request, Response,
};
use md_export_core::{Assets, Error, OnError, Transform, apply_transform, parse};
use serde_json::{Value, json};

/// Answers with whatever the test gives, and keeps what it was sent.
struct Fake<F> {
    matches: Vec<Match>,
    answer: F,
    received: RefCell<Vec<Request>>,
}

impl<F: Fn(&Request) -> Result<Response, String>> Transform for Fake<F> {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn matches(&self) -> &[Match] {
        &self.matches
    }
    fn run(&self, request: &Request) -> Result<Response, String> {
        self.received.borrow_mut().push(request.clone());
        (self.answer)(request)
    }
}

fn wants(kind: &str, lang: Option<&str>) -> Match {
    Match {
        kind: kind.into(),
        lang: lang.map(Into::into),
    }
}

struct Outcome {
    received: Vec<Request>,
    root: Node,
    assets: Assets,
    warnings: Vec<String>,
}

fn run(
    markdown: &str,
    matches: Vec<Match>,
    on_error: OnError,
    answer: impl Fn(&Request) -> Result<Response, String>,
) -> Result<Outcome, Error> {
    let fake = Fake {
        matches,
        answer,
        received: RefCell::default(),
    };
    let mut warnings = vec![];
    let mut root = parse(markdown, &mut warnings).unwrap().root;
    let mut assets = Assets::from([("image1".into(), svg("old"))]);
    apply_transform(
        &fake,
        &json!({"size": 1}),
        Timestamp::UNIX_EPOCH,
        on_error,
        &mut root,
        &mut assets,
        &mut warnings,
    )?;
    Ok(Outcome {
        received: fake.received.into_inner(),
        root,
        assets,
        warnings: warnings.iter().map(ToString::to_string).collect(),
    })
}

/// Runs on `x` code blocks, whose errors stop it.
fn answer(markdown: &str, response: &Response) -> Result<Outcome, String> {
    let matches = vec![wants("code", Some("x"))];
    run(markdown, matches, OnError::Fail, |_| Ok(response.clone())).map_err(|e| e.to_string())
}

fn nodes(json: Value) -> Vec<Node> {
    serde_json::from_value(json).unwrap()
}

fn text(value: &str) -> Vec<Node> {
    nodes(json!([{"type": "paragraph", "children": [{"type": "text", "value": value}]}]))
}

fn replace(id: &str, nodes: Vec<Node>) -> Replacement {
    Replacement {
        id: id.into(),
        nodes,
    }
}

fn problem(id: Option<&str>, line: Option<usize>) -> Problem {
    Problem {
        id: id.map(Into::into),
        option: None,
        message: "wrong".into(),
        line,
    }
}

fn svg(text: &str) -> Asset {
    Asset {
        format: ImageFormat::Svg,
        data: format!("<svg>{text}</svg>").into_bytes(),
        inline: None,
    }
}

fn picture(name: &str) -> Vec<Node> {
    let image = json!({"type": "image", "url": format!("asset:{name}")});
    nodes(json!([{"type": "paragraph", "children": [image]}]))
}

/// The types and texts of a tree, in order.
fn outline(node: &Node) -> String {
    let inner: Vec<_> = node.children().iter().map(outline).collect();
    match &node.kind {
        Kind::Text { value } | Kind::Code { value, .. } => value.clone(),
        kind => format!("{}({})", kind.name(), inner.join(" ")),
    }
}

const TWO: &str = "```x\none\n```\n\n- ```X\n  two\n  ```\n\n```y\nthree\n```\n";

#[test]
fn sends_what_matches() {
    let echo = |request: &Request| {
        let same = |node: &md_export_contract::Matched| replace(&node.id, vec![node.node.clone()]);
        Ok(Response {
            replacements: request.nodes.iter().map(same).collect(),
            ..Response::default()
        })
    };
    let sent = |markdown, matches| {
        let done = run(markdown, matches, OnError::Fail, echo).unwrap();
        let requests = done.received.iter().flat_map(|request| &request.nodes);
        requests
            .map(|node| format!("{} {}", node.id, outline(&node.node)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sent(TWO, vec![wants("code", Some("x"))]),
        ["n1 one", "n2 two"]
    );
    let all = sent(TWO, vec![wants("code", None)]);
    assert_eq!(all, ["n1 one", "n2 two", "n3 three"]);
    let either = vec![wants("code", Some("y")), wants("thematicBreak", None)];
    assert_eq!(sent(TWO, either), ["n1 three"]);
    // Only the outermost.
    let quotes = sent("> a\n>\n> > b\n\n> c", vec![wants("blockquote", None)]);
    assert_eq!(quotes.len(), 2);
    assert_eq!(
        quotes[0],
        "n1 blockquote(paragraph(a) blockquote(paragraph(b)))"
    );
    assert_eq!(
        sent("a", vec![wants("root", None)]),
        ["n1 root(paragraph(a))"]
    );
}

#[test]
fn sends_the_date_and_options_and_only_when_something_matches() {
    let done = answer(
        "```x\n```",
        &Response {
            replacements: vec![replace("n1", vec![])],
            ..Response::default()
        },
    )
    .unwrap();
    assert_eq!(done.received[0].date, "1970-01-01T00:00:00Z");
    assert_eq!(done.received[0].options, json!({"size": 1}));
    assert_eq!(answer("text", &Response::default()).unwrap().received, []);
}

#[test]
fn puts_replacements_where_the_nodes_were() {
    // Out of order, and with more or fewer nodes than before.
    let done = answer(
        TWO,
        &Response {
            replacements: vec![
                replace("n2", vec![]),
                replace("n1", [text("a"), text("b")].concat()),
            ],
            ..Response::default()
        },
    )
    .unwrap();
    let expected = "root(paragraph(a) paragraph(b) list(listItem()) three)";
    assert_eq!(outline(&done.root), expected);
    // They count as being where the original was.
    let second = &done.root.children()[1];
    assert_eq!(second.position, done.root.children()[0].position);
    assert_eq!(second.position.unwrap().start.line, 1);
    assert_eq!(second.children()[0].position, second.position);
}

#[test]
fn replaces_inline_nodes_and_the_whole_document() {
    let once = |kind: &str, new: Value| {
        let response = Response {
            replacements: vec![replace("n1", nodes(new))],
            ..Response::default()
        };
        let done = run("a `b` c", vec![wants(kind, None)], OnError::Fail, |_| {
            Ok(response.clone())
        });
        done.map(|done| outline(&done.root))
            .map_err(|e| e.to_string())
    };
    let inline = once("inlineCode", json!([{"type": "text", "value": "d"}]));
    assert_eq!(inline.unwrap(), "root(paragraph(a  d  c))");
    let root = json!({"type": "root", "children": []});
    assert_eq!(once("root", json!([root])).unwrap(), "root()");
    for wrong in [json!([]), json!([root, root])] {
        let error = once("root", wrong).unwrap_err();
        assert_eq!(error, "fake: did not replace the document with exactly one");
    }
}

#[test]
fn every_id_needs_one_answer() {
    let error = |response: Response| answer(TWO, &response).err().unwrap();
    let one = || replace("n1", vec![]);
    let two = || replace("n2", vec![]);
    let missing = Response {
        replacements: vec![one()],
        ..Response::default()
    };
    assert_eq!(error(missing), r#"fake: did not answer "n2""#);
    let twice = Response {
        replacements: vec![one(), two()],
        errors: vec![problem(Some("n1"), None)],
        ..Response::default()
    };
    assert_eq!(error(twice), r#"fake: answered "n1" more than once"#);
    let unknown = Response {
        replacements: vec![one(), two(), replace("n3", vec![])],
        ..Response::default()
    };
    assert_eq!(
        error(unknown),
        r#"fake: answered "n3" which it was not sent"#
    );
    let nameless = Response {
        replacements: vec![one(), two()],
        errors: vec![problem(None, None)],
        ..Response::default()
    };
    assert_eq!(error(nameless), "fake: reported an error without an ID");
}

#[test]
fn nodes_must_fit_where_they_are_put() {
    let try_nodes = |new: Value| {
        answer(
            "```x\n```",
            &Response {
                replacements: vec![replace("n1", nodes(new))],
                ..Response::default()
            },
        )
        .map(|done| outline(&done.root))
    };
    let leaf = json!({"type": "text", "value": "a"});
    let paragraph = json!({"type": "paragraph", "children": [leaf]});
    let of = |kind: &str, child: &Value| json!({"type": kind, "children": [child]});
    let good = [
        paragraph.clone(),
        of("blockquote", &paragraph),
        of("list", &of("listItem", &paragraph)),
        of("table", &of("tableRow", &of("tableCell", &leaf))),
        json!({"type": "containerDirective", "name": "note", "children": [paragraph]}),
        json!({"type": "footnoteDefinition", "identifier": "a", "children": [paragraph]}),
        json!({"type": "heading", "depth": 1, "children": [of("strong", &leaf)]}),
    ];
    for node in good {
        assert!(try_nodes(json!([node])).is_ok(), "{node}");
    }
    let bad = [
        (leaf.clone(), "text"),
        (of("root", &paragraph), "root"),
        (of("listItem", &paragraph), "listItem"),
        (json!({"type": "html", "value": "<b>"}), "html"),
        (of("paragraph", &paragraph), "paragraph"),
        (of("blockquote", &leaf), "text"),
        (of("list", &paragraph), "paragraph"),
        (of("table", &of("tableCell", &leaf)), "tableCell"),
        (of("table", &of("tableRow", &leaf)), "text"),
        (of("paragraph", &of("emphasis", &paragraph)), "paragraph"),
    ];
    for (node, wrong) in bad {
        let error = format!("fake: put a node of type {wrong:?} where it cannot be");
        assert_eq!(try_nodes(json!([node])).unwrap_err(), error, "{node}");
    }
}

#[test]
fn images_get_names_of_their_own() {
    let done = answer(
        "```x\n```",
        &Response {
            replacements: vec![replace("n1", [picture("a"), picture("b")].concat())],
            assets: [("a".into(), svg("A")), ("b".into(), svg("B"))].into(),
            ..Response::default()
        },
    )
    .unwrap();
    let urls: Vec<_> = done
        .root
        .children()
        .iter()
        .map(|node| match &node.children()[0].kind {
            Kind::Image { url, .. } => url.as_str(),
            _ => "",
        })
        .collect();
    assert_eq!(urls, ["asset:image2", "asset:image3"]);
    assert_eq!(done.assets["image1"], svg("old"));
    assert_eq!(done.assets["image2"], svg("A"));
    assert_eq!(done.assets["image3"], svg("B"));
    assert_eq!(done.warnings, [""; 0]);
}

#[test]
fn images_from_before_may_be_kept_but_not_redefined() {
    let start = |response: Response| {
        let first = [wants("code", Some("x"))];
        let mut root = parse("```x\n```\n", &mut vec![]).unwrap().root;
        let mut assets = Assets::new();
        let made = Response {
            replacements: vec![replace("n1", picture("a"))],
            assets: [("a".into(), svg("A"))].into(),
            ..Response::default()
        };
        for (matches, response) in [(first, made), ([wants("paragraph", None)], response)] {
            let fake = Fake {
                matches: matches.into(),
                answer: move |_: &Request| Ok(response.clone()),
                received: RefCell::default(),
            };
            let date = Timestamp::UNIX_EPOCH;
            let warnings = &mut vec![];
            let options = Value::Null;
            apply_transform(
                &fake,
                &options,
                date,
                OnError::Fail,
                &mut root,
                &mut assets,
                warnings,
            )
            .map_err(|e| e.to_string())?;
        }
        Ok::<_, String>(assets.len())
    };
    let kept = Response {
        replacements: vec![replace("n1", picture("image1"))],
        ..Response::default()
    };
    assert_eq!(start(kept.clone()), Ok(1));
    let redefined = Response {
        assets: [("image1".into(), svg("B"))].into(),
        ..kept
    };
    let error = r#"fake: redefined the image "image1""#;
    assert_eq!(start(redefined), Err(error.into()));
}

#[test]
fn refuses_images_it_cannot_use() {
    let error = |name: &str, asset: Asset| {
        answer(
            "```x\n```",
            &Response {
                replacements: vec![replace("n1", picture(name))],
                assets: [("a".into(), asset)].into(),
                ..Response::default()
            },
        )
        .err()
        .unwrap()
    };
    // The document has an `image1`, but this node does not.
    assert_eq!(
        error("image1", svg("")),
        r#"fake: lacks the image "image1""#
    );
    let jpeg = Asset {
        format: ImageFormat::Jpeg,
        ..svg("")
    };
    assert_eq!(error("a", jpeg), r#"fake: image "a" is not an SVG or PNG"#);
    let broken = Asset {
        data: b"<svg></a>".into(),
        ..svg("")
    };
    assert!(error("a", broken).starts_with(r#"fake: image "a": "#));
}

#[test]
fn cleans_svgs_but_not_pngs() {
    let loads = svg(r#"<image href="http://example.com/a.png"/>"#);
    let png = Asset {
        format: ImageFormat::Png,
        data: b"\x89PNG".into(),
        inline: None,
    };
    let done = answer(
        "Text\n\n```x\n```",
        &Response {
            replacements: vec![replace("n1", [picture("a"), picture("b")].concat())],
            assets: [("a".into(), loads), ("b".into(), png.clone())].into(),
            ..Response::default()
        },
    )
    .unwrap();
    assert_eq!(done.assets["image2"], svg("<image/>"));
    assert_eq!(done.assets["image3"], png);
    let warning = "line 3: fake: an image's references to other files are left out";
    assert_eq!(done.warnings, [warning]);
}

#[test]
fn an_error_stops_the_conversion_or_leaves_the_node() {
    let response = Response {
        errors: vec![problem(Some("n1"), Some(2)), problem(Some("n2"), None)],
        warnings: vec![
            problem(Some("n2"), None),
            problem(None, None),
            problem(None, Some(9)),
        ],
        ..Response::default()
    };
    let error = answer(TWO, &response).err().unwrap();
    assert_eq!(error, "line 2: fake: wrong; more errors at line 5");

    let matches = vec![wants("code", Some("x"))];
    let done = run(TWO, matches, OnError::Warn, |_| Ok(response.clone())).unwrap();
    assert_eq!(outline(&done.root), "root(one list(listItem(two)) three)");
    let expected = [
        "line 5: fake: wrong",
        "fake: wrong",
        "line 9: fake: wrong",
        "line 2: fake: left as it was: wrong",
        "line 5: fake: left as it was: wrong",
    ];
    assert_eq!(done.warnings, expected);
}

#[test]
fn a_transform_that_fails_always_stops_the_conversion() {
    let matches = vec![wants("code", None)];
    let error = run(TWO, matches, OnError::Warn, |_| Err("crashed".into())).err();
    assert!(
        matches!(error, Some(Error::Plugin { name, message }) if name == "fake" && message == "crashed")
    );
}

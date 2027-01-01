use std::{cell::RefCell, fs, time::Duration};

use jiff::Timestamp;
use md_export_contract::{
    Align, Asset, File, Form, ImageFormat, Kind, Match, Need, Node, Problem, Replacement, Request,
    Response, Syntax,
};
use md_export_core::{
    Assets, Context, Directory, Error, OnError, Transform, apply_transform, parse,
};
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
    fn run(&self, request: &Request, _: Duration) -> Result<Response, String> {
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

/// A directory without files, for transforms that ask for none.
fn no_files() -> Directory {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/installed");
    Directory::new(&here, &here).unwrap()
}

static NO_VARIABLES: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();

fn context(files: &Directory, on_error: OnError) -> Context<'_> {
    Context {
        date: Timestamp::UNIX_EPOCH,
        on_error,
        files,
        syntax: &[Syntax::Math],
        variables: &NO_VARIABLES,
        design: None,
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
    run_with(&no_files(), markdown, matches, on_error, answer)
}

fn run_with(
    files: &Directory,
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
    let mut root = parse(markdown, &[Syntax::Math], &mut warnings)
        .unwrap()
        .root;
    let mut assets = Assets::from([("image1".into(), svg("old"))]);
    apply_transform(
        &fake,
        &json!({"size": 1}),
        &context(files, on_error),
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
        file: None,
    }
}

fn svg(text: &str) -> Asset {
    Asset {
        format: ImageFormat::Svg,
        data: format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1">{text}</svg>"#
        )
        .into_bytes(),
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
        Kind::Math { value } | Kind::InlineMath { value } => {
            format!("{}[{value}]", node.kind.name())
        }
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

/// The first node of a kind becomes `new`.
fn with_first(markdown: &str, kind: &str, new: Value) -> Result<Outcome, Error> {
    let response = Response {
        replacements: vec![replace("n1", nodes(new))],
        ..Response::default()
    };
    run(markdown, vec![wants(kind, None)], OnError::Fail, |_| {
        Ok(response.clone())
    })
}

#[test]
fn what_replaces_a_node_looks_like_it() {
    // The first node of each kind becomes `new`, whose data is then compared.
    let data = |markdown: &str, kind: &str, new: Value| {
        let done = with_first(markdown, kind, new);
        let line = json!(done.unwrap().root.children()[0]);
        let of = |node: &Value| node["data"].clone();
        let children = line["children"].as_array().unwrap();
        (of(&line), children.iter().map(of).collect::<Vec<_>>())
    };
    let texts = json!([
        {"type": "text", "value": "c"},
        {"type": "inlineCode", "value": "d"},
        {"type": "text", "value": "e", "data": {"style": ["mark"]}},
        {"type": "break"},
    ]);
    let (sub, mark) = (json!({"style": ["sub"]}), json!({"style": ["mark"]}));
    assert_eq!(
        data("<p align=center><sub>b</sub></p>", "text", texts.clone()),
        (
            json!({"align": "center"}),
            vec![sub.clone(), sub, mark.clone(), Value::Null]
        )
    );
    assert_eq!(
        data("b", "text", texts),
        (
            Value::Null,
            vec![Value::Null, Value::Null, mark, Value::Null]
        )
    );
}

#[test]
fn what_replaces_a_node_is_where_that_was() {
    let line = json!({"type": "paragraph", "children": []});
    let place = json!({"start": {"line": 9, "column": 1}, "end": {"line": 9, "column": 1}});
    let new = json!([
        line,
        {"type": "heading", "depth": 1, "children": [], "position": place},
        {"type": "table", "align": [], "children": [
            {"type": "tableRow", "children": [{"type": "tableCell", "children": []}]},
        ]},
        {"type": "code", "value": ""},
        {"type": "paragraph", "children": [], "data": {"align": "right"}},
        {"type": "blockquote", "children": [line]},
        {"type": "containerDirective", "name": "note", "attributes": {}, "children": [line]},
        {"type": "list", "ordered": false, "children": [
            {"type": "listItem", "children": [line]},
        ]},
    ]);
    let aligns = |markdown: &str| {
        let response = Response {
            replacements: vec![replace("n1", nodes(new.clone()))],
            ..Response::default()
        };
        let done = answer(markdown, &response).unwrap();
        let align = |node: &Node| node.align().map(|align| format!("{align:?}"));
        let blocks = done.root.children();
        let first = |node: &Node| node.children().first().cloned();
        let inside = blocks[5..].iter().filter_map(first);
        let inside = inside.map(|node| align(&node).or_else(|| align(&first(&node)?)));
        let blocks = blocks.iter().map(align);
        blocks.chain(inside).collect::<Vec<_>>()
    };
    let centre = || Some(String::from("Center"));
    let right = || Some(String::from("Right"));
    let mut expected = vec![centre(), centre(), centre(), centre(), right()];
    expected.extend([None, None, None, centre(), centre(), None]);
    let code = "```x\n```";
    let centred = format!("<div align=center>\n\n{code}\n\n</div>");
    assert_eq!(aligns(&centred), expected);
    let mut expected = vec![None; 11];
    expected[4] = right();
    assert_eq!(aligns(code), expected);
}

#[test]
fn a_label_and_a_column_can_have_their_own_place() {
    let cell = |align: &str| json!({"type": "tableCell", "children": [], "data": {"align": align}});
    let label = json!({"type": "paragraph", "children": [], "data": {"directiveLabel": true}});
    let new = nodes(json!([
        {"type": "containerDirective", "name": "details", "attributes": {}, "children": [label]},
        {"type": "table", "align": [null, "right"], "children": [
            {"type": "tableRow", "children": [cell("left"), cell("left")]},
        ]},
    ]));
    let response = Response {
        replacements: vec![replace("n1", new)],
        ..Response::default()
    };
    let centred = "<div align=center>\n\n```x\n```\n\n</div>";
    let done = answer(centred, &response).unwrap();
    let [details, table] = done.root.children() else {
        panic!("{:?}", done.root);
    };
    assert_eq!(details.children()[0].align(), None);
    let Kind::Table { align, children } = &table.kind else {
        panic!("{table:?}");
    };
    assert_eq!(align, &[Some(Align::Center), Some(Align::Right)]);
    let cells = children[0].children();
    let own = |cell: &Node| cell.align() == Some(Align::Left);
    assert!(cells.iter().all(own), "{cells:?}");
}

#[test]
fn links_lead_to_what_replaces_a_node() {
    let names = |markdown: &str, kind: &str, new: Value| {
        let done = with_first(markdown, kind, new);
        done.map(|done| {
            let names = std::iter::once(&done.root)
                .chain(done.root.children())
                .map(|node| node.names().join(" "));
            names.collect::<Vec<_>>()
        })
    };
    let text = json!([{"type": "text", "value": "a"}]);
    let line = json!({"type": "paragraph", "children": text});
    let line_of =
        |names: Value| json!({"type": "paragraph", "children": text, "data": {"names": names}});
    let code = "<a id=a></a>\n\n```\nx\n```";
    let quote = "<blockquote id=a><p id=b>x</p><p id=c>y</p></blockquote>";
    assert_eq!(
        names(code, "code", json!([line, line])).unwrap(),
        ["", "a", ""]
    );
    let new = json!([line, line_of(json!(["b"]))]);
    assert_eq!(names(quote, "blockquote", new).unwrap(), ["", "a c", "b"]);
    let new = json!([line_of(json!(["d"]))]);
    assert_eq!(names(quote, "blockquote", new).unwrap(), ["", "a b c d"]);
    let root = json!([{"type": "root", "children": [line]}]);
    assert_eq!(names(quote, "root", root).unwrap(), ["", ""]);
    for length in [0, 8000] {
        let new = json!([line_of(json!(["x".repeat(length)]))]);
        let error = names(code, "code", new).unwrap_err().to_string();
        assert!(error.contains("gave a place an unusable name"), "{error}");
    }
    let new = json!([line_of(json!(["x".repeat(7999)]))]);
    assert!(names(code, "code", new).is_ok());
}

#[test]
fn links_lead_to_what_is_beside_a_removed_node() {
    let note = json!({"type": "footnoteDefinition", "identifier": "a", "children": []});
    let empty = json!({"type": "paragraph", "children": [], "data": {"names": ["y"]}});
    let (code, end) = ("<a id=a></a>\n\n```\nx\n```", "\n\n<a id=b></a>");
    let after = |new: &Value, markdown: &str| {
        let root = with_first(markdown, "code", new.clone()).unwrap().root;
        json!(root)["children"].clone()
    };
    for new in [json!([]), json!([note])] {
        let next = after(&new, &format!("{code}\n\n[^1]: n\n\n- c"));
        let list = next.as_array().unwrap().iter();
        let list: Vec<_> = list.filter(|node| node["type"] == "list").collect();
        assert_eq!(list[0]["data"]["names"], json!(["a"]));
        let before = after(&new, &format!("- c\n\n{code}{end}"));
        let item = &before[0]["children"][0]["children"][0]["children"][0];
        assert_eq!(item["data"]["names"], json!(["a", "b"]), "{before}");
        let inside = after(&new, &format!("> c\n>\n> ```\n> x\n> ```{end}\n\nd"));
        assert_eq!(inside[1]["data"]["names"], json!(["b"]), "{inside}");
    }
    // As a file that has nothing but places.
    let next = after(&json!([empty]), &format!("{code}\n\nc"));
    assert_eq!(next[0]["data"]["names"], json!(["a", "y"]));
    assert_eq!(after(&json!([]), code), json!([]));
    // What is after code stays after what replaces it.
    let text = json!([{"type": "text", "value": "a"}]);
    let line = json!({"type": "paragraph", "children": text});
    let last = after(&json!([line, line, note]), &format!("{code}{end}"));
    assert_eq!(last[0]["data"]["names"], json!(["a"]));
    assert_eq!(last[1]["children"][0]["data"]["names"], json!(["b"]));
    let own = json!({"type": "code", "value": "a", "data": {"endNames": ["b"]}});
    let last = after(&json!([own, line]), &format!("{code}{end}"));
    assert_eq!(last[0]["data"]["endNames"], json!(["b"]));
    assert_eq!(last[1]["children"][0]["data"], Value::Null);
    let bad = json!([{"type": "code", "value": "a", "data": {"endNames": [""]}}]);
    let error = with_first(code, "code", bad).map(|_| ()).unwrap_err();
    assert!(error.to_string().contains("an unusable name"), "{error}");
}

#[test]
fn a_table_without_rows_is_not_drawn_and_only_code_has_an_end() {
    let after = |markdown: &str, kind: &str, new: Value| {
        let root = with_first(markdown, kind, new).unwrap().root;
        json!(root)["children"].clone()
    };
    let table = "<table id=a><tr id=b><td id=c>x</table>\n\ny";
    for kind in ["tableRow", "tableCell"] {
        let left = after(table, kind, json!([]));
        assert_eq!(left.as_array().unwrap().len(), 1, "{left}");
        assert_eq!(left[0]["data"]["names"], json!(["a", "b", "c"]));
    }
    // The names after code are for code only.
    let text = json!([{"type": "text", "value": "a"}]);
    let copied = json!([{"type": "paragraph", "children": text, "data": {"endNames": ["b"]}}]);
    let left = after("```\nx\n```\n\n<a id=b></a>", "code", copied);
    assert_eq!(left[0]["data"], Value::Null);
    assert_eq!(left[0]["children"][0]["data"]["names"], json!(["b"]));
}

#[test]
fn an_image_needs_a_usual_size() {
    let sized = |data: Value| {
        let image = json!({"type": "image", "url": "a.png", "data": data});
        let line = nodes(json!([{"type": "paragraph", "children": [image]}]));
        let response = Response {
            replacements: vec![replace("n1", line)],
            ..Response::default()
        };
        answer("```x\n```", &response).map(|_| ())
    };
    for data in [
        json!({"width": 0.5}),
        json!({"width": 100_000, "height": 100_000}),
        json!({"width": {"percent": 50}}),
    ] {
        assert_eq!(sized(data.clone()), Ok(()), "{data}");
    }
    for data in [
        json!({"width": 0}),
        json!({"width": 100_001}),
        json!({"width": {"percent": 0}}),
        json!({"width": 1, "height": -1}),
    ] {
        let error = sized(data.clone()).unwrap_err();
        assert_eq!(error, "fake: gave an image an unusable size", "{data}");
    }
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
        let mut root = parse("```x\n```\n", &[], &mut vec![]).unwrap().root;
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
            let warnings = &mut vec![];
            let options = Value::Null;
            apply_transform(
                &fake,
                &options,
                &context(&no_files(), OnError::Fail),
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
        data: b"\x89PNG\r\n\x1a\nrest".into(),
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

/// Replaces `x` code with these nodes.
fn put(new: Value) -> Result<Outcome, String> {
    let response = Response {
        replacements: vec![replace("n1", nodes(new))],
        ..Response::default()
    };
    answer("```x\n```", &response)
}

#[test]
fn refuses_what_no_renderer_could_draw() {
    let cell = json!({"type": "tableCell", "children": []});
    let table = |rows: Value| json!({"type": "table", "children": rows});
    let row = |cells: Value| json!({"type": "tableRow", "children": cells});
    let note = json!({"type": "footnoteReference", "identifier": "a"});
    let mut deep = json!({"type": "blockquote", "children": []});
    for _ in 1..30 {
        deep = json!({"type": "blockquote", "children": [deep]});
    }
    for (node, expected) in [
        (
            json!({"type": "heading", "depth": 0, "children": []}),
            "fake: made a heading of depth 0, not 1 to 6",
        ),
        (
            json!({"type": "heading", "depth": 7, "children": []}),
            "fake: made a heading of depth 7, not 1 to 6",
        ),
        (
            json!({"type": "list", "ordered": true, "start": 1_000_000_000, "children": []}),
            "fake: made a list that starts at 1000000000, above 999999999",
        ),
        (
            table(json!([])),
            r#"fake: made a node of type "table" with nothing in it"#,
        ),
        (
            table(json!([row(json!([]))])),
            r#"fake: made a node of type "tableRow" with nothing in it"#,
        ),
        (
            table(json!([row(vec![cell.clone(); 101].into())])),
            "line 1: fake: table with more than 100 columns",
        ),
        (
            json!({"type": "paragraph", "children": [note]}),
            r#"fake: left a reference to the footnote "a", but not the footnote"#,
        ),
        (
            deep.clone(),
            "line 1: fake: nested more than 29 levels deep",
        ),
    ] {
        assert_eq!(put(json!([node])).err().as_deref(), Some(expected));
    }
    for node in [
        json!({"type": "heading", "depth": 6, "children": []}),
        json!({"type": "list", "ordered": true, "start": 999_999_999, "children": []}),
        table(json!([row(vec![cell; 100].into())])),
        deep["children"][0].clone(),
    ] {
        assert_eq!(put(json!([node])).err(), None);
    }
}

#[test]
fn a_footnote_counts_where_it_is_referred_to() {
    let deep = |kind: &str, levels: usize, inside: Value| {
        (0..levels).fold(
            inside,
            |inside, _| json!({"type": kind, "children": [inside]}),
        )
    };
    let try_levels = |levels| {
        let reference = json!({"type": "footnoteReference", "identifier": "a"});
        let text = json!({"type": "paragraph", "children": [reference]});
        let note = deep(
            "blockquote",
            13,
            json!({"type": "paragraph", "children": []}),
        );
        let note = json!({"type": "footnoteDefinition", "identifier": "a", "children": [note]});
        put(json!([deep("blockquote", levels, text), note])).err()
    };
    // The note's deepest is at 15, and the reference at 2 more than its quotes.
    assert_eq!(try_levels(12), None);
    let error = "line 1: fake: nested more than 29 levels deep";
    assert_eq!(try_levels(13).as_deref(), Some(error));
}

#[test]
fn fills_in_what_mdast_leaves_out() {
    let text = |value: &str| json!({"type": "text", "value": value});
    let cell = |value: &str| json!({"type": "tableCell", "children": [text(value)]});
    let done = put(json!([
        {"type": "list", "ordered": true, "children": []},
        {"type": "list", "children": []},
        {"type": "list", "ordered": true, "start": 3, "children": []},
        {"type": "table", "align": ["left"], "children": [
            {"type": "tableRow", "children": [cell("a")]},
            {"type": "tableRow", "children": [cell("b"), cell("c")]},
        ]},
    ]))
    .unwrap();
    let children = done.root.children();
    let starts = children.iter().filter_map(|node| match node.kind {
        Kind::List { start, .. } => Some(start),
        _ => None,
    });
    assert_eq!(starts.collect::<Vec<_>>(), [Some(1), None, Some(3)]);
    let table = &children[3];
    assert_eq!(
        outline(table),
        "table(tableRow(tableCell(a) tableCell()) tableRow(tableCell(b) tableCell(c)))"
    );
    assert!(matches!(&table.kind, Kind::Table { align, .. } if align.len() == 2));
}

fn needs(all: &[(&str, Form)]) -> Response {
    let need = |(path, form): &(&str, Form)| Need {
        path: (*path).into(),
        form: *form,
    };
    Response {
        contract: md_export_contract::CONTRACT,
        needs: all.iter().map(need).collect(),
        ..Response::default()
    }
}

/// What a transform gets when it asks for these files, and what else it leads to.
fn ask_for(
    files: &[(&str, &[u8])],
    markdown: &str,
    all: &[(&str, Form)],
) -> (std::collections::BTreeMap<String, File>, Outcome) {
    let folder = tempfile::tempdir().unwrap();
    let docs = folder.path().join("docs");
    for (path, data) in files {
        let path = docs.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
    let files = Directory::new(&docs, &docs).unwrap();
    let matches = vec![wants("code", Some("x"))];
    let done = run_with(&files, markdown, matches, OnError::Fail, |request| {
        if request.files.is_empty() {
            return Ok(needs(all));
        }
        let parts = request
            .files
            .values()
            .filter_map(|file| file.mdast.as_ref());
        let nodes = parts.flat_map(|part| part.children().to_vec()).collect();
        Ok(Response {
            replacements: vec![replace("n1", nodes)],
            ..Response::default()
        })
    })
    .unwrap();
    (done.received.last().unwrap().files.clone(), done)
}

#[test]
fn gives_files_in_the_forms_asked_for() {
    let (files, done) = ask_for(
        &[
            ("a.md", b"\xef\xbb\xbf# A"),
            ("b.md", b"[b"),
            ("c", b"\xff"),
            ("../out.md", b""),
            ("asset.md", b"\n![](asset:image1)"),
            ("rule.md", b"---\n\nNot settings.\n\n---\n"),
        ],
        "```x\n```",
        &[
            ("a.md", Form::Text),
            ("a.md", Form::Mdast),
            ("a.md", Form::Text),
            ("b.md", Form::Text),
            ("c", Form::Text),
            ("../out.md", Form::Mdast),
            ("none.md", Form::Text),
            ("asset.md", Form::Mdast),
            ("rule.md", Form::Mdast),
            ("rule.md", Form::Text),
        ],
    );
    assert_eq!(done.received.len(), 2);
    assert_eq!(files["a.md"].text.as_deref(), Some("# A"));
    let root = files["a.md"].mdast.as_ref().unwrap();
    assert_eq!(outline(root), "root(heading(A))");
    assert_eq!(files["b.md"].mdast, None);
    // Text between two rules is not front matter to leave out.
    let rule = &files["rule.md"];
    assert!(rule.text.is_some() && rule.mdast.is_none());
    let error = rule.error.as_deref().unwrap();
    assert!(error.starts_with("line 3: front matter: "), "{error}");
    for (path, error) in [
        ("c", "not UTF-8 text"),
        ("../out.md", "outside the image root"),
        ("none.md", "not found"),
        (
            "asset.md",
            "line 2: asset:image1 is a name for plugins, not an image",
        ),
    ] {
        let expected = File {
            error: Some(error.into()),
            ..File::default()
        };
        assert_eq!(files[path], expected, "{path}");
    }
}

#[test]
fn a_part_means_the_same_in_the_main_document() {
    let part = "---\ndate: never\n---\n[a](b.md) [c][d] ![e](f%20g.png) [h](#i) [j](https://k.l/m) \
                [n](/o) [p](mailto:q@r.s) [t](uv%3Aw)\n\nSee[^1] $x$ <u>\n\n[^1]: Note\n\n[d]: ../t.md\n";
    let path = "sub #1/part.md";
    let main = "Main[^1]\n\n```x\n```\n\n[^1]: Own\n";
    let (files, done) = ask_for(&[(path, part.as_bytes())], main, &[(path, Form::Mdast)]);
    let root = files[path].mdast.as_ref().unwrap();
    let mut urls = vec![];
    let mut notes = vec![];
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        assert_eq!(node.file(), Some(path));
        match &node.kind {
            Kind::Link { url, .. } | Kind::Image { url, .. } => urls.push(url.as_str()),
            Kind::FootnoteDefinition { identifier, .. }
            | Kind::FootnoteReference { identifier } => {
                notes.push(identifier.as_str());
            }
            _ => {}
        }
        pending.extend(node.children().iter().rev());
    }
    let expected = [
        "sub%20%231/b.md",
        "sub%20%231/../t.md",
        "sub%20%231/f%20g.png",
        "#i",
        "https://k.l/m",
        "/o",
        "mailto:q@r.s",
        "uv%3Aw",
    ];
    assert_eq!(urls, expected);
    assert_eq!(notes, [format!("{path}:1"), format!("{path}:1")]);
    assert!(outline(root).contains("inlineMath[x]"));
    // Counted in the file, front matter included.
    assert_eq!(
        done.warnings,
        [format!("{path} line 6: HTML is left out: <u>")]
    );
    assert_eq!(done.root.children()[0].file(), None);
}

#[test]
fn footnotes_of_a_part_never_take_a_name_in_use() {
    let main = "Main[^a.md:1]\n\n```x\n```\n\n[^a.md:1]: Own\n";
    let (files, _) = ask_for(
        &[("a.md", b"A[^1]\n\n[^1]: Note\n")],
        main,
        &[("a.md", Form::Mdast)],
    );
    let root = files["a.md"].mdast.as_ref().unwrap();
    let expected = Kind::FootnoteReference {
        identifier: "a.md:1+".into(),
    };
    assert_eq!(root.children()[0].children()[1].kind, expected);
}

#[test]
fn a_folder_like_a_scheme_stays_a_folder() {
    if cfg!(windows) {
        return; // no file can have a colon in its name
    }
    let (files, _) = ask_for(
        &[("ab:c/a.md", b"[a](b.md)")],
        "```x\n```",
        &[("ab:c/a.md", Form::Mdast)],
    );
    let root = files["ab:c/a.md"].mdast.as_ref().unwrap();
    let link = &root.children()[0].children()[0].kind;
    assert!(
        matches!(link, Kind::Link { url, .. } if url == "./ab:c/b.md"),
        "{link:?}"
    );
}

#[test]
fn a_transform_may_only_ask_so_often_and_not_while_answering() {
    let ask_until = |times: usize| {
        let asked = RefCell::new(0);
        run(
            "```x\n```",
            vec![wants("code", None)],
            OnError::Fail,
            |_| {
                *asked.borrow_mut() += 1;
                if *asked.borrow() <= times {
                    return Ok(needs(&[("a", Form::Text)]));
                }
                Ok(Response {
                    replacements: vec![replace("n1", vec![])],
                    ..Response::default()
                })
            },
        )
        .err()
        .map(|error| error.to_string())
    };
    assert_eq!(ask_until(10), None);
    let error = "fake: asked for files more than 10 times";
    assert_eq!(ask_until(11).as_deref(), Some(error));

    let both = Response {
        warnings: vec![problem(None, None)],
        ..needs(&[("a", Form::Text)])
    };
    let error = answer("```x\n```", &both).err();
    assert_eq!(
        error.as_deref(),
        Some("fake: asked for files and answered at once")
    );
}

#[test]
fn problems_in_a_part_name_its_file() {
    let from = json!({"file": "a.md"});
    let position = json!({"start": {"line": 7, "column": 1}, "end": {"line": 7, "column": 2}});
    let made =
        json!([{"type": "code", "lang": "y", "value": "", "data": from, "position": position}]);
    let mut root = parse("```x\n```\n", &[], &mut vec![]).unwrap().root;
    let mut warnings = vec![];
    let made = Response {
        replacements: vec![replace("n1", nodes(made))],
        ..Response::default()
    };
    let in_file = |line, file: Option<&str>| Problem {
        file: file.map(Into::into),
        ..problem(None, line)
    };
    let second = Response {
        replacements: vec![replace("n1", text("a"))],
        warnings: vec![
            problem(Some("n1"), None),
            problem(Some("n1"), Some(9)),
            in_file(None, Some("b.md")),
            in_file(Some(2), Some("b\n.md")),
        ],
        ..Response::default()
    };
    for (lang, response) in [("x", made), ("y", second)] {
        let fake = Fake {
            matches: vec![wants("code", Some(lang))],
            answer: move |_: &Request| Ok(response.clone()),
            received: RefCell::default(),
        };
        let files = no_files();
        apply_transform(
            &fake,
            &Value::Null,
            &context(&files, OnError::Fail),
            &mut root,
            &mut Assets::new(),
            &mut warnings,
        )
        .unwrap();
    }
    let warnings: Vec<_> = warnings.iter().map(ToString::to_string).collect();
    let expected = [
        "a.md line 7: fake: wrong",
        "a.md line 9: fake: wrong",
        "b.md: fake: wrong",
        "b .md line 2: fake: wrong",
    ];
    assert_eq!(warnings, expected);
    let replaced = &root.children()[0].children()[0];
    assert_eq!(replaced.file(), Some("a.md"));
    assert_eq!(replaced.position.unwrap().start.line, 7);
}

#[test]
fn an_image_must_be_what_it_says() {
    let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
    let asset = |format, data: &[u8], height: Option<f64>| Asset {
        format,
        data: data.into(),
        inline: height.map(|height| md_export_contract::Inline { height, depth: 0.0 }),
    };
    let error = |asset: Asset| {
        let response = Response {
            replacements: vec![replace("n1", picture("a"))],
            assets: [("a".into(), asset)].into(),
            ..Response::default()
        };
        answer("```x\n```", &response).err()
    };
    let wrong = r#"fake: image "a" is not of the type it gives"#;
    assert_eq!(
        error(asset(ImageFormat::Svg, &png, None)).as_deref(),
        Some(wrong)
    );
    assert_eq!(
        error(asset(ImageFormat::Png, b"<svg/>", None)).as_deref(),
        Some(wrong)
    );
    assert_eq!(error(asset(ImageFormat::Png, &png, Some(0.5))), None);
    let huge = asset(ImageFormat::Png, &png, Some(1e300));
    assert!(error(huge).is_some());
    let flat = error(asset(ImageFormat::Png, &png, Some(0.0)));
    assert_eq!(
        flat.as_deref(),
        Some(r#"fake: image "a" has an unusable `inline` size"#)
    );
}

#[test]
fn a_node_keeps_the_file_of_its_own_position() {
    let position = json!({"start": {"line": 7, "column": 1}, "end": {"line": 7, "column": 2}});
    let data = json!({"file": "a.md"});
    let quote = json!([{"type": "blockquote", "position": position, "data": data, "children": [
        {"type": "thematicBreak", "position": position},
        {"type": "thematicBreak", "data": {"file": "b.md"}},
    ]}]);
    let mut root = put(quote).unwrap().root;
    let echo = Fake {
        matches: vec![wants("blockquote", None)],
        answer: |request: &Request| {
            Ok(Response {
                replacements: vec![replace("n1", vec![request.nodes[0].node.clone()])],
                ..Response::default()
            })
        },
        received: RefCell::default(),
    };
    apply_transform(
        &echo,
        &Value::Null,
        &context(&no_files(), OnError::Fail),
        &mut root,
        &mut Assets::new(),
        &mut vec![],
    )
    .unwrap();
    let places: Vec<_> = root.children()[0]
        .children()
        .iter()
        .map(|node| (node.file(), node.position.unwrap().start.line))
        .collect();
    // The second had no position, so it is where the code block was.
    assert_eq!(places, [(None, 7), (None, 1)]);
}

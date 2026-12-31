use md_export_contract::{Kind, Node, Syntax};
use md_export_core::{Document, Metadata, parse};
use serde_json::{Value, json};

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
fn author_and_authors_take_the_same() {
    for field in ["author", "authors"] {
        for (given, expected) in [
            ("Ada", &["Ada"][..]),
            ("[Ada, Grace]", &["Ada", "Grace"]),
            ("{ name: Ada, title: Dr, url: a }", &["Ada"]),
            (
                "\n  - name: Ada\n    key: a\n  - grace\n  - { key: bo, title: Dr }",
                &["Ada", "grace", "bo"],
            ),
            ("{ name: ~, key: ada }", &["ada"]),
            ("{ name: ' ', key: ada }", &["ada"]),
            ("[]", &[]),
            ("", &[]),
        ] {
            let (document, warnings) = read(&format!("---\n{field}: {given}\n---\n"));
            assert_eq!(document.metadata.authors, expected, "{field}: {given}");
            assert_eq!(warnings, Vec::<String>::new());
        }
        for wrong in [
            "[{ title: Dr }]",
            "{ url: a }",
            "{ name: 5, key: ada }",
            "[[Ada]]",
            "[~]",
        ] {
            let text = format!("---\ntitle: A\n{field}: {wrong}\n---\n");
            let error = parse(&text, &[], &mut vec![]).unwrap_err().to_string();
            let expected = "line 3: front matter: `author` and `authors` take a name, a table with a `name`, or a list of those";
            assert!(error.starts_with(expected), "{wrong}: {error}");
        }
    }
}

#[test]
fn only_one_of_author_and_authors_may_have_names() {
    for text in [
        "author:\nauthors: Ada",
        "author: []\nauthors: Ada",
        "author: Ada\nauthors: []",
    ] {
        let (document, _) = read(&format!("---\n{text}\n---\n"));
        assert_eq!(document.metadata.authors, ["Ada"], "{text}");
    }
    let text = "---\nextra:\n  authors: Bo\nauthors: [Ada]\nauthor: Ada\n---\n";
    let error = parse(text, &[], &mut vec![]).unwrap_err().to_string();
    let expected = "line 4: front matter: `author` and `authors` mean the same; keep only one";
    assert_eq!(error, expected);
}

#[test]
fn fields_that_do_nothing_give_a_warning() {
    let config = |field, line| {
        format!("line {line}: front matter: `{field}` is ignored, as it goes in the config")
    };
    for (yaml, expected) in [
        ("title: \"A\nplugins: b\"", vec![]),
        ("{title: A, design: b}", vec![config("design", 1)]),
        ("  \"design\": b", vec![config("design", 2)]),
        (
            "on_error: warn\nplugins:\n  pdf: {}\ndesign : modern",
            vec![
                config("on_error", 2),
                config("plugins", 3),
                config("design", 5),
            ],
        ),
        (
            "tags: [a]\nlayout: post\ndescription: |\n  design: b\nauthors_note: c\nfonts: {}\nversion: 2\nformat: pdf",
            vec![],
        ),
    ] {
        assert_eq!(read(&format!("---\n{yaml}\n---\n")).1, expected, "{yaml}");
    }
}

/// The tree without where each node is.
fn tree(markdown: &str) -> (Value, Vec<String>) {
    fn clean(node: &mut Value) {
        node.as_object_mut().unwrap().remove("position");
        let children = node.get_mut("children").and_then(Value::as_array_mut);
        children.into_iter().flatten().for_each(clean);
    }
    let (document, warnings) = read(markdown);
    let mut tree = serde_json::to_value(document.root).unwrap();
    clean(&mut tree);
    (tree, warnings)
}

#[test]
fn html_makes_what_markdown_does() {
    for (html, markdown) in [
        ("<h2>A <i>b</i></h2>", "## A *b*"),
        (
            "a <strong>b</strong> <s>c</s> <tt>d</tt>",
            "a **b** ~~c~~ `d`",
        ),
        ("<p>a</p><p>b<br>c", "a\n\nb<br>c"),
        ("<div>\n  a   b\n  c\n</div>", "a b\nc"),
        ("<a href=' b ' title=c>a</a>", "[a](b 'c')"),
        ("<a href=b><img src=c alt=d></a>", "[![d](c)](b)"),
        ("<picture><source srcset=e><img src=c></picture>", "![](c)"),
        ("<ul><li>a<li>b<ol><li>c</ol></ul>", "- a\n- b\n  1. c"),
        ("<ol start=3><li>a</ol>", "3. a"),
        ("<ul><li><p>a</p><li><p>b</p></ul>", "- a\n\n- b"),
        ("<ul><li>a</li><ul><li>b</ul></ul>", "- a\n  - b"),
        ("<blockquote>a<hr>b</blockquote>", "> a\n>\n> ---\n>\n> b"),
        ("<pre lang=c>\na\n\n b\n</pre>", "```c\na\n\n b\n```"),
        (
            "<table><tr><th>a<th>b<tr><td>c</table>",
            "| a | b |\n| - | - |\n| c | |",
        ),
        (
            "<table><tr><th align=center>a<th align=left>b<tr><td><div align=center>c</div><td align=left>d</table>",
            "| a | b |\n| :-: | :- |\n| c | d |",
        ),
        // One element goes around what cannot be in it.
        ("<a href=b><h2>a</h2><p>c</p></a>", "## [a](b)\n\n[c](b)"),
        ("<b><ul><li>a</ul></b>", "- **a**"),
        ("<code>a <b>b</b><i></i></code>", "`a `**`b`**"),
        // It may start in one piece of HTML and end in another, with Markdown between.
        ("<div>\n\n# a\n\n- b\n\n</div>\n\nc", "# a\n\n- b\n\nc"),
        ("- a <b>b *c*</b>\n- d", "- a **b *c***\n- d"),
        ("a <a href=b>*c* `d`</a>", "a [*c* `d`](b)"),
        ("| a |\n| :-: |\n| <b>b</b> |", "| a |\n| :-: |\n| **b** |"),
        // Those that are broken, as a browser reads them.
        ("<b>a <i>b</b></i> c", "**a *b*** c"),
        ("<b>a\n\nb</b> c", "**a**\n\n**b** c"),
        ("<b><b><b>a</b> b", "**a b**"),
        ("a</b></div></table> b", "a b"),
        ("<table>a<tr><th>b</table>", "a\n\n| b |\n| - |"),
        ("> <div>a\n\nb", "> a\n\nb"),
        ("a <!-- b --> c</p>d", "a c\n\nd"),
        (
            "a &lt;b&gt; <span>&amp;amp; \u{a0}&copy;</span>",
            "a \\<b> &amp;amp; \u{a0}\u{a9}",
        ),
    ] {
        let (found, warnings) = tree(html);
        assert_eq!(found, tree(markdown).0, "{html}");
        assert_eq!(warnings, Vec::<String>::new(), "{html}");
    }
}

#[test]
fn what_html_cannot_be_is_left_out_with_a_warning() {
    for (html, markdown, expected) in [
        ("a <u>b</u>", "a b", "line 1: HTML is left out: <u>"),
        (
            "a\n\n<dl><dt>b<dd>c</dl>",
            "a\n\nb\n\nc",
            "line 3: HTML is left out: <dl>",
        ),
        (
            "a <script>b **c**</script> d",
            "a d",
            "line 1: HTML is left out, with what is in it: <script>",
        ),
        (
            "<style>\n\nb <i>\n</style>\n\nc",
            "c",
            "line 1: HTML is left out, with what is in it: <style>",
        ),
        // It does not take what is after it.
        (
            "a <script> b\n\nc",
            "a\n\nc",
            "line 1: HTML is left out, with what is in it: <script>",
        ),
        (
            "<div\nid=a\n\nb",
            "b",
            "line 1: HTML that does not end is left out",
        ),
        (
            "a <img alt=b>",
            "a b",
            "line 1: HTML is left out: <img> without `src`",
        ),
        (
            "<pre>\n<b>a</b></pre>",
            "```\na\n```",
            "line 2: HTML is left out: <b> in <pre>",
        ),
        (
            "<h2>a<ol><li>b<li>c</ol></h2>",
            "## a<br>1\\. b<br>2\\. c",
            "line 1: a list becomes lines of text, as nothing else fits in a cell or heading",
        ),
    ] {
        let (found, warnings) = tree(html);
        assert_eq!(found, tree(markdown).0, "{html}");
        assert_eq!(
            warnings.first().map(String::as_str),
            Some(expected),
            "{html}"
        );
    }
}

#[test]
fn what_only_a_browser_takes_for_a_comment_gives_a_warning() {
    for (html, name, line) in [
        ("a <?php b ?><!-- d -->", "<?php>", 1),
        ("a\n\n<!foo b>", "<!foo>", 3),
        ("a<template>b <?php c ?> d</template>", "<template>", 1),
        ("<div>\n<![CDATA[ b\nc ]]>\n</div>\n\na", "<![CDATA[>", 2),
    ] {
        let (found, warnings) = tree(html);
        assert_eq!(found, tree("a").0, "{html}");
        let expected = format!("line {line}: HTML is left out, with what is in it: {name}");
        assert_eq!(warnings, [expected], "{html}");
    }
}

/// The names of places in a document, each with the first text at or after it, or the kind of node if there is none in that.
fn places(markdown: &str) -> Vec<(String, String)> {
    fn words(node: &Node) -> Option<String> {
        let own = match &node.kind {
            Kind::Text { value } | Kind::InlineCode { value } | Kind::Code { value, .. } => {
                Some(value.clone())
            }
            _ => None,
        };
        own.or_else(|| node.children().iter().find_map(words))
    }
    fn find(node: &Node, found: &mut Vec<(String, String)>) {
        let text = words(node).unwrap_or_else(|| node.kind.name().into());
        let place = format!("{}: {text}", node.kind.name());
        let names = node.names().iter().chain(node.end_names());
        found.extend(names.map(|name| (name.clone(), place.clone())));
        node.children().iter().for_each(|child| find(child, found));
    }
    let mut found = vec![];
    find(&parse(markdown, &[], &mut vec![]).unwrap().root, &mut found);
    found
}

fn check_places(cases: &[(&str, &[&str])]) {
    for (markdown, expected) in cases {
        let found = places(markdown);
        let found = found.iter().map(|(name, at)| format!("{name} {at}"));
        assert_eq!(found.collect::<Vec<_>>(), *expected, "{markdown}");
    }
}

#[test]
fn a_place_is_where_the_next_thing_is_drawn() {
    check_places(&[
        ("<a name=x></a>\n\n# b", &["x heading: b"]),
        ("<a id=x name=y></a>\n\n- b", &["x list: b", "y list: b"]),
        ("<a id=x name=x>b</a>", &["x text: b"]),
        ("a <a id=x></a>b", &["x text: b"]),
        ("a <b><a id=x></a></b><br>*b*", &["x emphasis: b"]),
        ("a <a id=x></a>\n\nb", &["x text: a"]),
        ("a<br><a id=x></a>\n\nb", &["x text: a"]),
        ("a\n\n<a id=x></a>", &["x text: a"]),
        ("# b <a id=x></a>", &["x heading: b"]),
        (
            "<h2 id=x><a id=y></a>b</h2>",
            &["x heading: b", "y heading: b"],
        ),
        ("<h2 id=x></h2>\n\nb", &["x paragraph: b"]),
        (
            "<div id=x><section id=y><p id=z>b</div>",
            &["x paragraph: b", "y paragraph: b", "z paragraph: b"],
        ),
        (
            "<a id=x></a><img id=y src=b.png>",
            &["x image: image", "y image: image"],
        ),
        (
            "<span id=x><code id=y>a<b id=z>b</b></code></span>",
            &["x inlineCode: a", "y inlineCode: a", "z inlineCode: a"],
        ),
        ("<kbd>a<a id=x></a><b>b</b></kbd>", &["x text: ab"]),
        (
            "<pre id=x>a<b id=y>b</b></pre>",
            &["x code: ab", "y code: ab"],
        ),
        (
            "<a id=x href=c.md></a><a href=c.md><b id=y></b></a>b",
            &["x text: b", "y text: b"],
        ),
    ]);
}

#[test]
fn a_block_starts_the_places_around_and_in_it() {
    check_places(&[
        ("<hr id=x>", &["x thematicBreak: thematicBreak"]),
        ("<u id=x>b</u>", &["x text: b"]),
        ("a <img id=x> b", &["x text: b"]),
        (
            "<ul id=x><li id=y>a<li><a id=z></a></ul>",
            &["x list: a", "y listItem: a", "z listItem: listItem"],
        ),
        (
            "<table><thead id=w><tr id=x></tr><tbody><tr id=y><td>a</table>",
            &["w tableRow: a", "x tableRow: a", "y tableRow: a"],
        ),
        (
            "a<table><tbody id=x><tr id=y></table>b",
            &["x paragraph: b", "y paragraph: b"],
        ),
        ("<li id=x>a", &["x list: a"]),
        (
            "<details id=x><summary id=y>a</summary><a id=z></a>\n\nb</details>",
            &[
                "x containerDirective: a",
                "y paragraph: a",
                "z paragraph: b",
            ],
        ),
        (
            "<details><summary id=x></summary>\n\nb</details>",
            &["x paragraph: b"],
        ),
        ("a[^1]\n\n[^1]: <a id=x></a>b", &["x text: b"]),
        ("a[^1]\n\n[^1]: <a id=x></a>", &["x paragraph: paragraph"]),
        ("<a id=x>\n\nb\n\nc", &["x paragraph: b"]),
        (
            "<a name=x><p>a<a name=y>b",
            &["x paragraph: a", "y text: b"],
        ),
        ("<b name=x id=''>a</b><td id=x>", &[]),
        ("a<script id=x></script>", &[]),
        ("<a id=x></a>", &[]),
    ]);
    let long = |length: usize| places(&format!("<b id={}>a</b>", "x".repeat(length)));
    assert_eq!((long(7999).len(), long(8000).len()), (1, 0));
}

#[test]
fn a_place_at_the_end_is_the_last_thing_drawn() {
    let end = "\n\n<a id=x></a>";
    for (markdown, expected) in [
        ("- a\n- b\n\n  - c **d**", "x text: d"),
        ("- a\n-", "x listItem: listItem"),
        ("> a\n> 1. b", "x text: b"),
        ("|a|b|\n|-|-|\n|c|d|", "x text: d"),
        ("|a|b|\n|-|-|\n|c||", "x tableCell: tableCell"),
        ("a\n# b *c*", "x heading: b "),
        (
            "<details><summary>a</summary>\n\nb\n\n</details>",
            "x text: b",
        ),
        ("a\n***", "x thematicBreak: thematicBreak"),
        ("b[^1] c\n\n[^1]: a", "x text:  c"),
        ("- a\n\n  ```\n  b\n  ```", "x code: b"),
    ] {
        check_places(&[(&format!("{markdown}{end}"), &[expected])]);
    }
    let root = parse(&format!("```\na\n```{end}"), &[], &mut vec![]).unwrap();
    let code = &root.root.children()[0];
    assert_eq!((code.names().len(), code.end_names().len()), (0, 1));
    check_places(&[(
        "<table><tr><td>a<ul><li>b</ul><a id=x></a></table>c",
        &["x text: \u{2022} b"],
    )]);
}

#[test]
fn a_table_keeps_its_places() {
    let table = "<table id=t><caption id=c>C</caption><tbody id=b><tr id=r><td id=d><p id=p>a</p><td><a id=e></a>\
                 <tr><td><ul><li id=i>f</li></ul><td id=j><table><tr id=k><td id=l>g</table></table>";
    let found = places(table);
    let found: Vec<_> = found
        .iter()
        .map(|(name, at)| format!("{name} {at}"))
        .collect();
    let expected = [
        "t containerDirective: a",
        "b tableRow: a",
        "r tableRow: a",
        "d tableCell: a",
        "p text: a",
        "e tableCell: tableCell",
        "i text: \u{2022} f",
        "j tableCell: g",
        "k text: g",
        "l text: g",
        "c paragraph: C",
    ];
    assert_eq!(found, expected);
}

#[test]
fn merged_cells_become_single_ones() {
    for (html, markdown) in [
        (
            "<tr><th colspan=2>a<th>b<tr><td>c<td>d<td>e",
            "| a | | b |\n| - | - | - |\n| c | d | e |",
        ),
        (
            "<tr><th>a<th>b<tr><td rowspan=2>c<td>d<tr><td>e",
            "| a | b |\n| - | - |\n| c | d |\n| | e |",
        ),
        (
            "<tr><th>a<th>b<tr><td>c<td rowspan=0>d<tr><td>e<tr>",
            "| a | b |\n| - | - |\n| c | d |\n| e | |",
        ),
        (
            "<tr><th>a<th>b<tr><td colspan=100>c",
            "| a | b |\n| - | - |\n| c | |",
        ),
    ] {
        let (found, warnings) = tree(&format!("<table>{html}</table>"));
        assert_eq!(found, tree(markdown).0, "{html}");
        let expected = "line 1: merged cells of a table become single ones";
        assert_eq!(warnings, [expected], "{html}");
    }
    // Nothing is beside or below them.
    let (_, warnings) = tree("<table><tr><td colspan=9 rowspan=9>a</table>");
    assert_eq!(warnings, Vec::<String>::new());
}

#[test]
fn what_markdown_cannot_say_is_in_the_data_of_nodes() {
    let text = |value: &str, style: Value| json!({"type": "text", "value": value, "data": {"style": style}});
    let plain = |value: &str| json!({"type": "text", "value": value});
    let line = |children: Value| json!({"type": "paragraph", "children": children});
    let aligned = |value: &str, align: &str| json!({"type": "paragraph", "children": [plain(value)], "data": {"align": align}});
    for (html, expected) in [
        (
            "H<sub>2</sub>O",
            line(json!([plain("H"), text("2", json!(["sub"])), plain("O")])),
        ),
        (
            "<mark>*a* <sup>b</sup></mark>",
            line(json!([
                {"type": "emphasis", "children": [text("a", json!(["mark"]))]},
                text(" ", json!(["mark"])),
                text("b", json!(["mark", "sup"])),
            ])),
        ),
        ("<p align=Center>a", aligned("a", "center")),
        ("<div align=right>\n\na\n\n</div>", aligned("a", "right")),
        (
            "<div align=center><p align=left>a</div>",
            aligned("a", "left"),
        ),
        ("<p align=justify>a", line(json!([plain("a")]))),
        // Its markers would stay at the side.
        (
            "<div align=center><ul><li>a</ul></div>",
            json!({"type": "list", "ordered": false, "start": null, "spread": false, "children": [
                {"type": "listItem", "checked": null, "children": [line(json!([plain("a")]))]},
            ]}),
        ),
        (
            "<details open>\n<summary>a</summary>\n\nb\n\n</details>",
            json!({"type": "containerDirective", "name": "details", "attributes": {"open": true}, "children": [
                {"type": "paragraph", "children": [plain("a")], "data": {"directiveLabel": true}},
                line(json!([plain("b")])),
            ]}),
        ),
        (
            "<details>b</details>",
            json!({"type": "containerDirective", "name": "details", "attributes": {}, "children": [
                line(json!([plain("b")])),
            ]}),
        ),
    ] {
        let (found, warnings) = tree(html);
        assert_eq!(found["children"], json!([expected]), "{html}");
        assert_eq!(warnings, Vec::<String>::new(), "{html}");
    }
}

#[test]
fn each_key_is_one_text() {
    for (html, expected) in [
        (
            "<kbd>a<!-- --><span>b</span></kbd><kbd>c</kbd>",
            &["ab", "c"][..],
        ),
        ("<kbd>a <b>b `c`</b></kbd>", &["a b c"]),
        ("<kbd><kbd>a</kbd>b</kbd>", &["a", "b"]),
        ("<kbd>`a`</kbd>", &["a"]),
    ] {
        let (found, _) = tree(html);
        let nodes = found["children"][0]["children"].as_array().unwrap();
        let texts: Vec<_> = nodes.iter().map(|node| &node["value"]).collect();
        assert_eq!(texts, expected, "{html}");
        for node in nodes {
            assert_eq!(node["data"], json!({"style": ["kbd"]}), "{html}");
        }
    }
    let (found, _) = tree("<mark><kbd>a <b>b</b></kbd></mark>");
    let key = &found["children"][0]["children"][0];
    assert_eq!(key["data"]["style"], json!(["mark", "kbd"]));
}

#[test]
fn what_is_aligned_has_that_in_its_data() {
    let (found, _) = tree(
        "<div align=center>\n\n```x\na\n```\n\n> b\n\n- c\n\n<details><summary>d</summary>e</details>\n</div>",
    );
    let align = |path: &str| found.pointer(path).unwrap()["data"]["align"].clone();
    for path in [
        "/children/0",
        "/children/1/children/0",
        "/children/3/children/1",
    ] {
        assert_eq!(align(path), "center", "{path}");
    }
    // The markers of these stay at the side.
    for path in [
        "/children/2/children/0/children/0",
        "/children/3/children/0",
    ] {
        assert_eq!(align(path), Value::Null, "{path}");
    }
}

#[test]
fn comments_go_without_a_warning() {
    let text = "a<br>b<BR />c <!-- note -->\n\n<!-- a\nb -->\n";
    let (document, warnings) = read(text);
    assert_eq!(document.root.children().len(), 1);
    assert_eq!(warnings, Vec::<String>::new());
    // Beside other HTML too.
    let (_, warnings) = tree("<div>a<!-- <b> > c --><!doctype html><!></div>");
    assert_eq!(warnings, Vec::<String>::new());
}

#[test]
fn what_html_makes_has_its_place_in_the_source() {
    let (document, warnings) =
        read("a\n\n<div>\n  <h2>é</h2><p>b\n</div>\n\n> x\n>\n> <p>c\n> <u>d</u></p>\n");
    let place = |node: &Node| {
        let position = node.position.unwrap();
        let (start, end) = (position.start, position.end);
        [start.line, start.column, end.line, end.column]
    };
    let blocks = document.root.children();
    assert_eq!(place(&blocks[0]), [1, 1, 1, 2]);
    assert_eq!(place(&blocks[1]), [4, 3, 4, 8]);
    assert_eq!(place(&blocks[1].children()[0]), [4, 7, 4, 8]);
    assert_eq!(place(&blocks[2]), [4, 16, 5, 1]);
    assert_eq!(place(&blocks[3].children()[1]), [9, 6, 10, 7]);
    assert_eq!(warnings, ["line 10: HTML is left out: <u>"]);
}

#[test]
fn too_much_html_is_an_error_or_soon_read() {
    let part = |parts: usize, text: &str| text.repeat(parts);
    for (html, error) in [
        (
            part(100_000, "<div>"),
            "too many elements inside each other",
        ),
        (part(100_000, "<b>"), "too many elements inside each other"),
        (
            part(100, "<blockquote>") + "a",
            "nested more than 28 levels",
        ),
        (
            part(20_000, "<table><tr><td>"),
            "too many elements inside each other",
        ),
        (
            String::from("<table>") + &part(200, "<td>") + "</table>",
            "more than 100 columns",
        ),
        (
            String::from("<table>") + &part(20_000, "<tr><td colspan=90>a<td>b"),
            "more than 500000 empty cells",
        ),
        (
            String::from("<table>") + &part(90, "<td>a") + &part(6_000, "<tr><td>b"),
            "more than 500000 empty cells",
        ),
        (
            String::from("<table>") + &part(90, "<td rowspan=0>a") + &part(6_000, "<tr><td>b"),
            "more than 500000 empty cells",
        ),
    ] {
        let start: String = html.chars().take(40).collect();
        let found = parse(&html, &[], &mut vec![]).unwrap_err().to_string();
        assert!(found.contains(error), "{start}: {found}");
    }
    // The deepest there may be, and a large table without an empty cell.
    parse(&(part(198, "<div>") + "a"), &[], &mut vec![]).unwrap();
    let row = String::from("<tr>") + &part(100, "<td>a");
    let table = String::from("<table>") + &part(2_600, &row);
    parse(&table, &[], &mut vec![]).unwrap();
    // Each would take minutes, or all memory, if the time grew with the square of the length.
    for html in [
        part(20_000, "<b title=a><i>b\n\n"),
        part(20_000, "*a<table>*\n\n"),
        part(20_000, "<a href=b><p>c</a>"),
        String::from("<table>") + &part(50_000, "<b>c</b>"),
        part(50_000, "<li>"),
        String::from("<h1>") + &part(100_000, "<br>") + "a",
        part(100_000, "<a id=a></a>"),
        String::from("<table>") + &part(50_000, "<tr id=a></tr>") + "<tr><td>a",
        String::from("a") + &part(50_000, "<b><a id=a></a></b>"),
        String::from("<div title=\"") + &part(50_000, "<a>\n"),
    ] {
        parse(&html, &[], &mut vec![]).unwrap();
    }
}

#[test]
fn an_image_has_the_size_that_html_gives() {
    for (size, expected) in [
        ("width=200", json!({"width": 200.0})),
        ("width=50%", json!({"width": {"percent": 50.0}})),
        (
            "width='200px' height=' 12.5'",
            json!({"width": 200.0, "height": 12.5}),
        ),
        ("height=50% width=auto", Value::Null),
        ("width=0 height=-5", Value::Null),
        ("width=99999999999", json!({"width": 100_000.0})),
    ] {
        let (found, _) = tree(&format!("<img src=a {size}>"));
        let image = &found["children"][0]["children"][0];
        assert_eq!(image["data"], expected, "{size}");
    }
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

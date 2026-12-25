use md_export_contract::Node;

#[test]
fn reads_and_writes_mdast() {
    let json = r#"{"type":"heading","depth":2,"children":[{"type":"text","value":"Hi"},{"type":"break"}],"position":{"start":{"line":1,"column":1},"end":{"line":1,"column":6}},"data":{"file":"a.md"}}"#;
    let node: Node = serde_json::from_str(json).unwrap();
    assert_eq!(node.children().len(), 2);
    assert_eq!(serde_json::to_string(&node).unwrap(), json);
}

#[test]
fn refuses_an_unknown_node() {
    assert!(serde_json::from_str::<Node>(r#"{"type":"mystery"}"#).is_err());
}

#[test]
fn a_name_is_the_type_in_json() {
    let nodes = r#"[
        {"type":"root","children":[]}, {"type":"paragraph","children":[]},
        {"type":"heading","depth":1,"children":[]}, {"type":"thematicBreak"},
        {"type":"blockquote","children":[]}, {"type":"list","children":[]},
        {"type":"listItem","children":[]}, {"type":"code","value":""}, {"type":"html","value":""},
        {"type":"text","value":""}, {"type":"emphasis","children":[]}, {"type":"strong","children":[]},
        {"type":"delete","children":[]}, {"type":"inlineCode","value":""}, {"type":"math","value":""},
        {"type":"inlineMath","value":""}, {"type":"break"},
        {"type":"link","url":"","children":[]}, {"type":"image","url":""},
        {"type":"footnoteReference","identifier":""},
        {"type":"footnoteDefinition","identifier":"","children":[]}, {"type":"table","children":[]},
        {"type":"tableRow","children":[]}, {"type":"tableCell","children":[]},
        {"type":"containerDirective","name":"","children":[]}
    ]"#;
    for node in serde_json::from_str::<Vec<Node>>(nodes).unwrap() {
        assert_eq!(
            serde_json::to_value(&node).unwrap()["type"],
            node.kind.name()
        );
    }
}

use md_export_contract::Node;

#[test]
fn reads_and_writes_mdast() {
    let json = r#"{"type":"heading","depth":2,"children":[{"type":"text","value":"Hi"},{"type":"break"}],"position":{"start":{"line":1,"column":1},"end":{"line":1,"column":6}}}"#;
    let node: Node = serde_json::from_str(json).unwrap();
    assert_eq!(node.children().len(), 2);
    assert_eq!(serde_json::to_string(&node).unwrap(), json);
}

#[test]
fn refuses_an_unknown_node() {
    assert!(serde_json::from_str::<Node>(r#"{"type":"mystery"}"#).is_err());
}

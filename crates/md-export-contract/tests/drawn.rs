use md_export_contract::{Drawn, RenderResponse};
use serde_json::{Value, json};

#[test]
fn a_renderer_gives_a_file_or_pages() {
    let drawn = |mut answer: Value| {
        answer["contract"] = json!(1);
        let answer: RenderResponse = serde_json::from_value(answer).unwrap();
        answer.drawn()
    };
    let (a, b) = (b"a".to_vec(), b"b".to_vec());
    assert_eq!(
        drawn(json!({ "output": "YQ==" })),
        Ok(Drawn::File(a.clone()))
    );
    assert_eq!(
        drawn(json!({ "pages": ["YQ==", "Yg=="] })),
        Ok(Drawn::Pages(vec![a, b]))
    );
    for wrong in [
        json!({}),
        json!({ "output": "YQ==", "pages": ["Yg=="] }),
        json!({ "pages": ["YQ==", ""] }),
    ] {
        assert!(drawn(wrong.clone()).is_err(), "{wrong}");
    }
}

use mbos::{template_payload, Store};
use serde_json::json;
#[test]
fn live_file_projection() {
    let mut s = Store::open(":memory:").unwrap();
    s.put("cost", "data", 0, json!({"amount":50}), "owner")
        .unwrap();
    s.put(
        "letter",
        "document",
        0,
        template_payload("Live {{cost:amount}}, fixed {{cost:amount@1}}").unwrap(),
        "owner",
    )
    .unwrap();
    assert_eq!(
        s.model_files().unwrap(),
        vec!["cost.json".to_owned(), "letter.md".to_owned()]
    );
    let first = s.model_file("letter.md").unwrap();
    assert!(first.starts_with("Live 50, fixed 50"));
    s.put("cost", "data", 1, json!({"amount":60}), "owner")
        .unwrap();
    assert!(s
        .model_file("letter.md")
        .unwrap()
        .starts_with("Live 60, fixed 50"));
    assert!(first.starts_with("Live 50, fixed 50"));
    assert!(s.model_file("../cost.json").is_err());
    assert!(s.model_file("cost.md").is_err());
    assert!(s.model_file("missing.json").is_err());
}

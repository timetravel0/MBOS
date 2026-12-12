use mbos::{model_api::dispatch, Store};
use serde_json::{json, Value};
fn fixture(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}
#[test]
fn versioned_ontology_and_instances() {
    let mut s = Store::open(":memory:").unwrap();
    let schema = fixture(include_str!("../examples/ontology/business.json"));
    let project = fixture(include_str!("../examples/ontology/project.json"));
    let budget = fixture(include_str!("../examples/ontology/budget.json"));
    s.put("business", "ontology", 0, schema.clone(), "steward")
        .unwrap();
    s.put("p42", "instance", 0, project.clone(), "engineering")
        .unwrap();
    s.put("budget", "instance", 0, budget.clone(), "finance")
        .unwrap();
    assert_eq!(s.impact("p42").unwrap(), vec!["budget"]);
    let before = s.head().unwrap();
    for (field, value) in [
        ("amount", json!(-1)),
        ("amount", json!("60000")),
        ("currency", json!("USD")),
    ] {
        let mut b = budget.clone();
        b["properties"][field] = value;
        assert!(s.put("budget", "instance", 1, b, "finance").is_err());
    }
    let mut b = budget.clone();
    b["relations"] = json!([]);
    assert!(s.put("budget", "instance", 1, b, "finance").is_err());
    let mut b = budget.clone();
    b["relations"][0]["target"] = json!("budget");
    assert!(s.put("budget", "instance", 1, b, "finance").is_err());
    let mut p = project.clone();
    p["properties"]["delivery"] = json!("2027-02-29");
    assert!(s.put("p42", "instance", 1, p, "engineering").is_err());
    let mut p = project.clone();
    p["type"] = json!("Budget");
    assert!(s.put("p42", "instance", 1, p, "engineering").is_err());
    assert!(s
        .put("business", "ontology", 1, schema.clone(), "finance")
        .is_err());
    assert_eq!(s.head().unwrap(), before);
    s.baseline("original", "steward").unwrap();
    let mut next = schema.clone();
    next["types"]["Budget"]["properties"]["amount"]["min"] = json!(70000);
    s.put("business", "ontology", 1, next, "steward").unwrap();
    let mut b = budget.clone();
    b["ontology_rev"] = json!(2);
    assert!(s
        .put("budget", "instance", 1, b.clone(), "finance")
        .is_err());
    b["properties"]["amount"] = json!(75000);
    s.put("budget", "instance", 1, b, "finance").unwrap();
    assert_eq!(s.get("budget", Some(1)).unwrap().2, budget);
    assert_eq!(
        dispatch(&mut s, &json!({"op":"ontologies"}), "local").unwrap()[0]["rev"],
        2
    );
    assert!(s.model_file("budget.json").unwrap().contains("75000"));
    let mut dest = Store::open(":memory:").unwrap();
    s.replay(&mut dest).unwrap();
    assert_eq!(dest.head().unwrap(), s.head().unwrap());
    assert_eq!(dest.impact("p42").unwrap(), s.impact("p42").unwrap());
    assert_eq!(dest.verify().unwrap(), s.verify().unwrap());
}
#[test]
fn invalid_ontology_never_enters_journal() {
    let mut s = Store::open(":memory:").unwrap();
    let mut schema = fixture(include_str!("../examples/ontology/business.json"));
    schema["relations"]["funds"]["to"] = json!("Missing");
    assert!(s.put("bad", "ontology", 0, schema, "steward").is_err());
    assert_eq!(s.head().unwrap(), mbos::GENESIS);
}

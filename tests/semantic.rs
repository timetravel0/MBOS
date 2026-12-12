use mbos::{Store, GENESIS};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn plan(head: &str) -> Value {
    let source = "Project P-42 has budget 60000 EUR.";
    let hash = Sha256::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    json!({"contract":"mbos.semantic.v1","head":head,"source":source,"source_hash":hash,"planner":"fixture-v1","unresolved":[],"document_id":"proposal","document_expected":0,"template":"Project {{p42:properties.name}} has budget {{budget:properties.amount}} EUR.","operations":[
        {"id":"business","kind":"ontology","expected":0,"payload":{"types":{"Entity":{"properties":{"name":{"type":"string","required":true}}},"Project":{"extends":"Entity","properties":{}},"Budget":{"properties":{"amount":{"type":"integer","min":0,"required":true}}}},"relations":{"funds":{"from":"Budget","to":"Entity","min":1,"max":1}}},"anchors":[{"path":"/types","start":0,"end":7,"quote":"Project"}]},
        {"id":"p42","kind":"instance","expected":0,"payload":{"ontology":"business","ontology_rev":1,"type":"Project","properties":{"name":"P-42"},"relations":[]},"anchors":[{"path":"/properties/name","start":8,"end":12,"quote":"P-42"}]},
        {"id":"budget","kind":"instance","expected":0,"payload":{"ontology":"business","ontology_rev":1,"type":"Budget","properties":{"amount":60000},"relations":[{"type":"funds","target":"p42","rev":null}]},"anchors":[{"path":"/properties/amount","start":24,"end":29,"quote":"60000"},{"path":"/relations/0","start":0,"end":29,"quote":"Project P-42 has budget 60000"}]}
    ]})
}
#[test]
fn complete_semantic_import() {
    let mut s = Store::open(":memory:").unwrap();
    let p = plan(GENESIS);
    let preview = s.semantic_import(&p, "local", None).unwrap();
    assert_eq!(s.head().unwrap(), GENESIS);
    assert_eq!(s.list().unwrap(), json!([]));
    let approval = preview["plan_hash"].as_str().unwrap();
    assert!(s.semantic_import(&p, "local", Some("wrong")).is_err());
    let result = s.semantic_import(&p, "local", Some(approval)).unwrap();
    assert_eq!(result["status"], "committed");
    assert_eq!(
        s.resolve("proposal").unwrap()["rendered"],
        "Project P-42 has budget 60000 EUR."
    );
    let head = s.head().unwrap();
    assert_eq!(
        s.semantic_import(&p, "local", Some(approval)).unwrap()["status"],
        "already_imported"
    );
    assert_eq!(s.head().unwrap(), head);
    let graph = s.trace("p42", None, 100).unwrap();
    assert!(graph["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["label"] == "funds"));
    assert_eq!(s.impact("p42").unwrap(), vec!["budget", "proposal"]);
    s.baseline("original", "local").unwrap();
    let mut budget = s.get("budget", None).unwrap().2;
    budget["properties"]["amount"] = json!(65000);
    s.put("budget", "instance", 1, budget, "local").unwrap();
    assert_eq!(
        s.resolve("proposal").unwrap()["rendered"],
        "Project P-42 has budget 65000 EUR."
    );
    assert_eq!(
        s.resolve_at("proposal", Some("original")).unwrap()["rendered"],
        "Project P-42 has budget 60000 EUR."
    );
    let mut dest = Store::open(":memory:").unwrap();
    s.replay(&mut dest).unwrap();
    assert_eq!(s.verify().unwrap(), dest.verify().unwrap());
}
#[test]
fn rejects_partial_stale_and_ambiguous_import() {
    let mut s = Store::open(":memory:").unwrap();
    let mut p = plan(GENESIS);
    p["operations"][2]["anchors"][0]["quote"] = json!("99999");
    assert!(s.semantic_import(&p, "local", None).is_err());
    assert_eq!(s.head().unwrap(), GENESIS);
    let mut p = plan(GENESIS);
    p["unresolved"] = json!(["conflicting value"]);
    assert!(s.semantic_import(&p, "local", None).is_err());
    assert_eq!(s.head().unwrap(), GENESIS);
    let p = plan(GENESIS);
    let preview = s.semantic_import(&p, "local", None).unwrap();
    s.put("unrelated", "data", 0, json!({}), "local").unwrap();
    assert!(s
        .semantic_import(&p, "local", preview["plan_hash"].as_str())
        .is_err());
    assert_eq!(s.list().unwrap().as_array().unwrap().len(), 1);
}

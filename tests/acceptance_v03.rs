use mbos::{Store, GENESIS};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn hash(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
#[test]
fn ten_documents_one_project() {
    let dir = std::env::temp_dir().join(format!("mbos-v03-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("workspace");
    let mut s = Store::open(&db).unwrap();
    assert_eq!(s.head().unwrap(), GENESIS);
    let native: Value =
        serde_json::from_str(include_str!("../examples/ontology/native.json")).unwrap();
    s.put("native", "ontology", 0, native, "local").unwrap();
    for i in 0..10 {
        let text = format!("Project Alpha P42. Delivery 2027-06-30. Document {i}.");
        let anchor = |path: &str, quote: &str| {
            let start = text.find(quote).unwrap();
            json!({"path":path,"start":start,"end":start+quote.len(),"quote":quote})
        };
        let ops = if i == 0 {
            json!([{"id":"project","kind":"instance","expected":0,"payload":{"ontology":"native","ontology_rev":1,"type":"Project","properties":{"name":"Alpha","code":"P42","delivery":"2027-06-30"},"relations":[]},"anchors":[anchor("/properties/name","Alpha"),anchor("/properties/code","P42"),anchor("/properties/delivery","2027-06-30")]}])
        } else {
            json!([])
        };
        let p = json!({"contract":"mbos.semantic.v1","head":s.head().unwrap(),"source":text,"source_hash":hash(&text),"planner":"deterministic-acceptance","unresolved":[],"document_id":format!("doc-{i}"),"document_expected":0,"template":format!("Project {{{{project:properties.name}}}} {{{{project:properties.code}}}}. Delivery {{{{project:properties.delivery}}}}. Document {i}."),"operations":ops});
        let before = s.head().unwrap();
        let preview = s.semantic_import(&p, "local", None).unwrap();
        assert_eq!(s.head().unwrap(), before);
        s.semantic_import(&p, "local", preview["plan_hash"].as_str())
            .unwrap();
        assert_eq!(s.resolve(&format!("doc-{i}")).unwrap()["rendered"], text);
    }
    assert_eq!(
        s.list()
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["kind"] == "instance")
            .count(),
        1
    );
    s.baseline("approved", "local").unwrap();
    let mut p = s.get("project", None).unwrap().2;
    p["properties"]["delivery"] = json!("2027-07-01");
    assert_eq!(
        s.what_if("project", 1, p.clone(), "local").unwrap()["impacts"]
            .as_array()
            .unwrap()
            .len(),
        10
    );
    s.put("project", "instance", 1, p, "local").unwrap();
    drop(s);
    let mut s = Store::open(&db).unwrap();
    for i in 0..10 {
        assert!(s.resolve(&format!("doc-{i}")).unwrap()["rendered"]
            .as_str()
            .unwrap()
            .contains("2027-07-01"));
        assert!(
            s.resolve_at(&format!("doc-{i}"), Some("approved")).unwrap()["rendered"]
                .as_str()
                .unwrap()
                .contains("2027-06-30")
        );
    }
    assert_eq!(
        s.classify("project", None).unwrap()["classes"],
        json!(["Project", "Entity"])
    );
    assert_eq!(s.impact("project").unwrap().len(), 10);
    let mut dest = Store::open(":memory:").unwrap();
    s.replay(&mut dest).unwrap();
    assert_eq!(s.verify().unwrap(), dest.verify().unwrap());
    drop(s);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn composition_rejects_conflict() {
    let a = json!({"types":{"Thing":{"properties":{}}},"relations":{}});
    let b = json!({"types":{"Other":{"extends":"Thing","properties":{}}},"relations":{}});
    assert!(mbos::analysis::compose(&json!([a, b])).is_ok());
    let c = json!({"types":{"Thing":{"properties":{"x":{"type":"string"}}}},"relations":{}});
    assert!(mbos::analysis::compose(&json!([a, c])).is_err());
}

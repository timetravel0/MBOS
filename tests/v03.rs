use mbos::{template_payload, Store};
use serde_json::{json, Value};
#[test]
fn native_ontology_identity_impact_and_coverage() {
    let mut s = Store::open(":memory:").unwrap();
    let schema: Value =
        serde_json::from_str(include_str!("../examples/ontology/native.json")).unwrap();
    s.put("native", "ontology", 0, schema, "local").unwrap();
    let project = json!({"ontology":"native","ontology_rev":1,"type":"Project","properties":{"name":"Alpha","code":"P42","delivery":"2027-06-30"},"relations":[]});
    s.put("p42", "instance", 0, project.clone(), "local")
        .unwrap();
    assert!(s
        .put("duplicate", "instance", 0, project.clone(), "local")
        .is_err());
    s.put(
        "report",
        "document",
        0,
        template_payload("Delivery {{p42:properties.delivery}}").unwrap(),
        "local",
    )
    .unwrap();
    let mut revised = project.clone();
    revised["properties"]["delivery"] = json!("2027-07-01");
    let head = s.head().unwrap();
    let result = s.what_if("p42", 1, revised.clone(), "local").unwrap();
    assert_eq!(s.head().unwrap(), head);
    assert!(result["impacts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["id"] == "report"));
    s.put("p42", "instance", 1, revised, "local").unwrap();
    let requirement = json!({"ontology":"native","ontology_rev":1,"type":"Requirement","properties":{"name":"Safety","code":"R1","description":"Verify safety"},"relations":[]});
    s.put("r1", "instance", 0, requirement.clone(), "local")
        .unwrap();
    let rule = json!({"ontology":"native","subject_type":"Requirement","relation":"evidence"});
    assert_eq!(
        s.coverage(&rule, None).unwrap()["entries"][0]["status"],
        "missing"
    );
    let evidence = json!({"ontology":"native","ontology_rev":1,"type":"Evidence","properties":{"name":"Check","subject_id":"r1","subject_rev":2,"result":"pass"},"relations":[]});
    s.put("e1", "instance", 0, evidence, "local").unwrap();
    let mut linked = requirement;
    linked["relations"] = json!([{"type":"evidence","target":"e1","rev":1}]);
    s.put("r1", "instance", 1, linked.clone(), "local").unwrap();
    assert_eq!(s.coverage(&rule, None).unwrap()["release_ready"], true);
    s.baseline("approved", "local").unwrap();
    linked["properties"]["description"] = json!("Changed");
    s.put("r1", "instance", 2, linked, "local").unwrap();
    assert_eq!(
        s.coverage(&rule, None).unwrap()["entries"][0]["status"],
        "stale"
    );
    assert_eq!(
        s.coverage(&rule, Some("approved")).unwrap()["release_ready"],
        true
    );
    let plan = json!({"operations":[{"id":"other","kind":"instance","payload":project,"identity_keys":["code"]}]});
    assert_eq!(s.reconcile(&plan).unwrap()["matches"][0]["existing"], "p42");
    assert!(s.verify().is_ok());
}

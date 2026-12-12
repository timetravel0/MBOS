use mbos::{template_payload, Store};
use serde_json::json;
#[test]
fn templates_follow_live_pinned_and_baseline() {
    let mut s = Store::open(":memory:").unwrap();
    s.put(
        "budget",
        "data",
        0,
        json!({"value":50000,"currency":"GBP"}),
        "owner",
    )
    .unwrap();
    let p=template_payload("Live {{budget:value}} {{budget:currency}}, fixed {{budget:value@1}}, again {{budget:value}}.").unwrap();
    assert_eq!(p["refs"].as_array().unwrap().len(), 3);
    s.put("proposal", "document", 0, p, "owner").unwrap();
    s.baseline("approved", "owner").unwrap();
    s.put(
        "budget",
        "data",
        1,
        json!({"value":60000,"currency":"GBP"}),
        "owner",
    )
    .unwrap();
    assert_eq!(
        s.resolve("proposal").unwrap()["rendered"],
        "Live 60000 GBP, fixed 50000, again 60000."
    );
    assert_eq!(
        s.resolve_at("proposal", Some("approved")).unwrap()["rendered"],
        "Live 50000 GBP, fixed 50000, again 50000."
    );
    assert_eq!(s.impact("budget").unwrap(), vec!["proposal".to_owned()]);
    let mut dest = Store::open(":memory:").unwrap();
    s.replay(&mut dest).unwrap();
    assert_eq!(
        s.resolve("proposal").unwrap(),
        dest.resolve("proposal").unwrap()
    );
    let dir = std::env::temp_dir().join(format!("mbos-template-{}", std::process::id()));
    s.render(&dir, None).unwrap();
    assert!(std::fs::read_to_string(dir.join("proposal.md"))
        .unwrap()
        .starts_with("Live 60000 GBP, fixed 50000, again 60000."));
    std::fs::remove_dir_all(dir).unwrap();
    let bad = template_payload("{{missing:value}}").unwrap();
    assert!(s.put("bad", "document", 0, bad, "owner").is_err());
    assert!(template_payload("{{budget:value@0}}").is_err());
    assert!(template_payload("{{budget:value").is_err());
    assert!(s
        .put(
            "bad",
            "document",
            0,
            json!({"text":"{{budget:value}}","template":true,"refs":[]}),
            "owner"
        )
        .is_err());
    s.verify().unwrap();
}

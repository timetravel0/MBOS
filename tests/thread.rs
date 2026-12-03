use mbos::Store;
use serde_json::json;

#[test]
fn document_thread() {
    let dir=std::env::temp_dir().join(format!("mbos-thread-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join("db");
    {
        let mut s=Store::open(&path).unwrap();
        assert_eq!(s.put("budget","data",0,json!({"value":50000}),"owner").unwrap(),1);
        for (id,rev) in [("report",json!(null)),("contract",json!(1))] {
            s.put(id,"document",0,json!({"text":"Budget","refs":[{"id":"budget","field":"value","rev":rev}]}),"owner").unwrap();
        }
        assert_eq!(s.put("budget","data",1,json!({"value":60000}),"owner").unwrap(),2);
        assert!(s.put("budget","data",1,json!({"value":1}),"owner").is_err());
        assert!(s.put("budget","data",2,json!({"other":1}),"owner").is_err());
        assert_eq!(s.impact("budget").unwrap(),vec!["report".to_owned()]);
        assert_eq!(s.baseline("approved").unwrap()["budget"],2);
        assert!(s.baseline("approved").is_err());
    }
    {
        let mut s=Store::open(&path).unwrap();
        assert_eq!(s.resolve("report").unwrap()["resolved"][0]["value"],60000);
        assert_eq!(s.resolve("contract").unwrap()["resolved"][0]["value"],50000);
        assert_eq!(s.restore("budget",1,2,"owner").unwrap(),3);
        assert_eq!(s.history("budget").unwrap().len(),3);
        assert_eq!(s.resolve("report").unwrap()["resolved"][0]["value"],50000);
        assert_eq!(s.resolve_at("report",Some("approved")).unwrap()["resolved"][0]["value"],60000);
        assert_eq!(s.resolve_at("contract",Some("approved")).unwrap()["resolved"][0]["value"],50000);
        assert!(s.resolve_at("report",Some("missing")).is_err());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_invalid_data_and_missing_reference(){
    let mut s=Store::open(":memory:").unwrap();
    assert!(s.put("x","data",0,json!(42),"owner").is_err());
    assert!(s.put("d","document",0,json!({"text":"x","refs":[{"id":"missing","field":"value"}]}),"owner").is_err());
    assert!(s.get("d",None).is_err());
}

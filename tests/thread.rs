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
        assert_eq!(s.baseline("approved","owner").unwrap()["budget"],2);
        assert!(s.baseline("approved","owner").is_err());
    }
    {
        let mut s=Store::open(&path).unwrap();
        assert_eq!(s.resolve("report").unwrap()["resolved"][0]["value"],60000);
        assert_eq!(s.resolve("contract").unwrap()["resolved"][0]["value"],50000);
        assert_eq!(s.restore("budget",1,2,"owner").unwrap(),3);
        assert_eq!(s.history("budget").unwrap().len(),3);
        assert_eq!(s.history("budget").unwrap()[2]["op"],"restore");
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

#[test]
fn replay_preserves_history_and_baselines(){
    let mut source=Store::open(":memory:").unwrap();
    source.put("a","data",0,json!({"value":1}),"owner").unwrap();
    source.put("d","document",0,json!({"text":"demo","refs":[{"id":"a","field":"value"}]}),"owner").unwrap();
    source.baseline("b","owner").unwrap();
    source.put("a","data",1,json!({"value":2}),"owner").unwrap();
    let mut dest=Store::open(":memory:").unwrap();
    assert_eq!(source.replay(&mut dest).unwrap(),4);
    assert_eq!(source.history("a").unwrap(),dest.history("a").unwrap());
    assert_eq!(source.resolve("d").unwrap(),dest.resolve("d").unwrap());
    assert_eq!(dest.resolve_at("d",Some("b")).unwrap()["resolved"][0]["value"],1);
    assert!(source.replay(&mut dest).is_err());
}

#[test]
fn crash_worker(){
    let Ok(path)=std::env::var("MBOS_TEST_CRASH_DB") else{return;};
    let c=rusqlite::Connection::open(path).unwrap();
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; BEGIN IMMEDIATE; INSERT INTO journal(record) VALUES ('{}'); INSERT INTO revisions VALUES ('partial',1,'data','{}','worker','worker',last_insert_rowid());").unwrap();
    std::process::exit(73);
}

#[test]
fn interrupted_transaction_is_not_visible(){
    let dir=std::env::temp_dir().join(format!("mbos-crash-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join("db");
    {
        let mut s=Store::open(&path).unwrap();
        s.put("committed","data",0,json!({"value":1}),"owner").unwrap();
    }
    let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","crash_worker"]).env("MBOS_TEST_CRASH_DB",&path).status().unwrap();
    assert_eq!(status.code(),Some(73));
    {
        let s=Store::open(&path).unwrap();
        assert!(s.get("partial",None).is_err());
        assert_eq!(s.get("committed",None).unwrap().2["value"],1);
        let mut dest=Store::open(":memory:").unwrap();
        assert_eq!(s.replay(&mut dest).unwrap(),1);
        assert!(dest.get("partial",None).is_err());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn identity_and_transitive_impact(){
    let mut s=Store::open(":memory:").unwrap();
    s.put("stable","data",0,json!({"name":"old","value":1}),"owner").unwrap();
    s.put("stable","data",1,json!({"name":"new","value":2}),"owner").unwrap();
    assert_eq!(s.get("stable",Some(1)).unwrap().2["name"],"old");
    assert_eq!(s.get("stable",None).unwrap().2["name"],"new");
    for id in ["a","b"]{
        s.put(id,"document",0,json!({"text":"source","refs":[{"id":"stable","field":"value"}]}),"owner").unwrap();
    }
    s.put("c","document",0,json!({"text":"derived","refs":[{"id":"a","field":"text"},{"id":"b","field":"text"}]}),"owner").unwrap();
    assert_eq!(s.impact("stable").unwrap(),vec!["a".to_owned(),"b".to_owned(),"c".to_owned()]);
    // A dependency cycle (a -> c -> a) must terminate and not report duplicates.
    s.put("a","document",1,json!({"text":"source","refs":[{"id":"stable","field":"value"},{"id":"c","field":"text"}]}),"owner").unwrap();
    assert_eq!(s.impact("stable").unwrap(),vec!["a".to_owned(),"b".to_owned(),"c".to_owned()]);
    assert_eq!(s.impact("c").unwrap(),vec!["a".to_owned()]);
}

#[test]
fn refuses_unversioned_database(){
    let dir=std::env::temp_dir().join(format!("mbos-schema-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join("db");
    rusqlite::Connection::open(&path).unwrap().execute_batch("CREATE TABLE events(seq INTEGER);").unwrap();
    assert!(Store::open(&path).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_the_authority_may_change_an_object(){
    let mut s=Store::open(":memory:").unwrap();
    s.put("budget","data",0,json!({"value":1}),"finance").unwrap();
    assert_eq!(s.authority("budget").unwrap().as_deref(),Some("finance"));
    assert!(s.put("budget","data",1,json!({"value":2}),"intruder").is_err());
    assert!(s.restore("budget",1,1,"intruder").is_err());
    assert!(s.transfer("budget",1,"intruder","intruder").is_err());
    // Readers from other authorities may still reference the object.
    s.put("report","document",0,json!({"text":"t","refs":[{"id":"budget","field":"value"}]}),"sales").unwrap();
    assert_eq!(s.transfer("budget",1,"controlling","finance").unwrap(),2);
    assert_eq!(s.authority("budget").unwrap().as_deref(),Some("controlling"));
    assert!(s.put("budget","data",2,json!({"value":3}),"finance").is_err());
    assert_eq!(s.put("budget","data",2,json!({"value":3}),"controlling").unwrap(),3);
    let h=s.history("budget").unwrap();
    assert_eq!((h[1]["op"].as_str(),h[1]["actor"].as_str(),h[1]["authority"].as_str()),(Some("transfer"),Some("finance"),Some("controlling")));
    let mut dest=Store::open(":memory:").unwrap();
    s.replay(&mut dest).unwrap();
    assert_eq!(dest.authority("budget").unwrap().as_deref(),Some("controlling"));
}

#[test]
fn replay_rejects_forged_unauthorized_record(){
    let dir=std::env::temp_dir().join(format!("mbos-forge-{}",std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join("db");
    Store::open(&path).unwrap().put("budget","data",0,json!({"value":1}),"finance").unwrap();
    // Bypass the engine and append a record written by a non-authority.
    let forged=json!({"op":"put","id":"budget","rev":2,"kind":"data","payload":{"value":999},"actor":"intruder","authority":"finance"});
    rusqlite::Connection::open(&path).unwrap().execute("INSERT INTO journal(record) VALUES (?)",[forged.to_string()]).unwrap();
    let mut dest=Store::open(":memory:").unwrap();
    assert!(Store::open(&path).unwrap().replay(&mut dest).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

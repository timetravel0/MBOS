use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

fn run(db: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_mbos"))
        .arg(db)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn documented_cli_workflow() {
    let dir = std::env::temp_dir().join(format!("mbos-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("demo.db");
    let rebuilt = dir.join("rebuilt.db");
    assert_eq!(
        run(&db, &["put", "budget", "data", "0", r#"{"value":50000}"#]),
        1
    );
    for (id, rev) in [("report", Value::Null), ("contract", json!(1))] {
        let doc =
            json!({"text":"Budget","refs":[{"id":"budget","field":"value","rev":rev}]}).to_string();
        assert_eq!(run(&db, &["put", id, "document", "0", &doc]), 1);
    }
    assert_eq!(
        run(&db, &["put", "budget", "data", "1", r#"{"value":60000}"#]),
        2
    );
    assert_eq!(
        run(&db, &["resolve", "report"])["resolved"][0]["value"],
        60000
    );
    assert_eq!(
        run(&db, &["resolve", "contract"])["resolved"][0]["value"],
        50000
    );
    assert_eq!(run(&db, &["impact", "budget"]), json!(["report"]));
    assert_eq!(
        run(&db, &["baseline", "approved"]),
        json!({"budget":2,"contract":1,"report":1})
    );
    assert_eq!(run(&db, &["restore", "budget", "1", "2"]), 3);
    assert_eq!(
        run(&db, &["resolve", "report"])["resolved"][0]["value"],
        50000
    );
    assert_eq!(
        run(&db, &["resolve", "report", "approved"])["resolved"][0]["value"],
        60000
    );
    for args in [
        vec!["put", "budget", "data", "1", r#"{"value":123}"#],
        vec!["put", "budget", "data", "3", r#"{"other":1}"#],
        vec!["baseline", "approved"],
    ] {
        assert!(!Command::new(env!("CARGO_BIN_EXE_mbos"))
            .arg(&db)
            .args(args)
            .output()
            .unwrap()
            .status
            .success());
    }
    assert_eq!(
        run(&db, &["get", "budget"]),
        json!([3,"data",{"value":50000}])
    );
    let intruder = Command::new(env!("CARGO_BIN_EXE_mbos"))
        .arg(&db)
        .args(["put", "budget", "data", "3", r#"{"value":1}"#])
        .env("MBOS_ACTOR", "intruder")
        .output()
        .unwrap();
    assert!(!intruder.status.success());
    assert!(String::from_utf8_lossy(&intruder.stderr).contains("not the authority"));
    assert_eq!(run(&db, &["authority", "budget"]), "local");
    assert_eq!(run(&db, &["replay", rebuilt.to_str().unwrap()]), 6);
    assert_eq!(run(&db, &["verify"])["records"], 6);
    let view = dir.join("view");
    assert_eq!(
        run(&db, &["render", view.to_str().unwrap(), "approved"])["files"],
        3
    );
    assert!(std::fs::read_to_string(view.join("report.md"))
        .unwrap()
        .contains("= 60000 (revision 2)"));
    assert_eq!(run(&rebuilt, &["head"]), run(&db, &["head"]));
    assert_eq!(
        run(&rebuilt, &["history", "budget"]),
        run(&db, &["history", "budget"])
    );
    assert_eq!(
        run(&rebuilt, &["resolve", "report", "approved"])["resolved"][0]["value"],
        60000
    );
    std::fs::remove_dir_all(dir).unwrap();
}

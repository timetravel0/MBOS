use serde_json::{json, Value};
use std::process::Command;
#[test]
fn simple_workspace() {
    let dir = std::env::temp_dir().join(format!("mbos-usability-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("workspace.db");
    let call = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mbos"))
            .arg(&db)
            .env("MBOS_ACTOR", "local")
            .args(args)
            .output()
            .unwrap()
    };
    let run = |args: &[&str]| -> Value {
        let o = call(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    };
    assert_eq!(run(&["list"]), json!([]));
    assert_eq!(run(&["create", "budget"]), 1);
    assert_eq!(run(&["set", "budget", "value", "50000"]), 2);
    assert_eq!(run(&["document", "report", "Budget report"]), 1);
    assert_eq!(run(&["link", "report", "budget", "value"]), 2);
    assert_eq!(run(&["document", "contract", "Approved quote"]), 1);
    assert_eq!(run(&["link", "contract", "budget", "value", "2"]), 2);
    assert_eq!(run(&["set", "budget", "value", "60000"]), 3);
    assert_eq!(run(&["resolve", "report"])["resolved"][0]["value"], 60000);
    assert_eq!(run(&["resolve", "contract"])["resolved"][0]["value"], 50000);
    assert_eq!(run(&["text", "report", "New title"]), 3);
    assert_eq!(run(&["resolve", "report"])["text"], "New title");
    assert_eq!(run(&["list"]).as_array().unwrap().len(), 3);
    assert!(!call(&["link", "report", "budget", "value"])
        .status
        .success());
    assert!(!call(&["set", "report", "value", "0"]).status.success());
    run(&["baseline", "approved"]);
    assert_eq!(run(&["baselines"]), json!(["approved"]));
    assert!(run(&["verify"])["head"].is_string());
    std::fs::remove_dir_all(dir).unwrap();
}

use serde_json::json;
#[test]
fn ids_by_prefix_and_rev() {
    let path = std::env::temp_dir().join(format!("mbos-ids-{}.db", std::process::id()));
    let mut s = mbos::Store::open(&path).unwrap();
    for id in [
        "runtime-app-a",
        "runtime-app-b",
        "runtime-apps",
        "runtime-ap",
        "x_runtime-app-c",
    ] {
        s.put(id, "data", 0, json!({}), mbos::ADMIN).unwrap();
    }
    s.put("runtime-app-a", "data", 1, json!({"v":2}), mbos::ADMIN)
        .unwrap();
    assert_eq!(
        s.ids("runtime-app-").unwrap(),
        ["runtime-app-a", "runtime-app-b"]
    );
    assert_eq!(
        s.ids("runtime-app").unwrap(),
        ["runtime-app-a", "runtime-app-b", "runtime-apps"]
    );
    assert_eq!(s.rev("runtime-app-a").unwrap(), Some(2));
    assert_eq!(s.rev("missing").unwrap(), None);
    std::fs::remove_file(path).ok();
}

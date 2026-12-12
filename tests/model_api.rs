use mbos::{model_api::dispatch, Store};
use serde_json::json;
#[test]
fn transport_cannot_select_actor() {
    let mut store = Store::open(":memory:").unwrap();
    dispatch(&mut store,&json!({"op":"put","id":"budget","kind":"data","expected":0,"payload":{"amount":50},"actor":"intruder"}),"finance").unwrap();
    assert_eq!(
        store.authority("budget").unwrap().as_deref(),
        Some("finance")
    );
    assert!(dispatch(&mut store,&json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":99},"actor":"finance"}),"intruder").is_err());
    assert_eq!(store.get("budget", None).unwrap().2["amount"], 50);
    dispatch(
        &mut store,
        &json!({"op":"put","id":"budget","kind":"data","expected":1,"payload":{"amount":60}}),
        "finance",
    )
    .unwrap();
    assert_eq!(store.get("budget", None).unwrap().2["amount"], 60);
}

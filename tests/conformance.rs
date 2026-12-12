//! Host runner for the shared host <-> ARM64 conformance vectors.
//! The same file is executed against the ARM64 model store by the
//! `conformance` test module in `arm64/mbos/model`; see
//! `arm64/mbos/model/conformance/README.md` for the DSL and the
//! documented divergences encoded as per-side expectations.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

const VECTORS: &str = include_str!("../arm64/mbos/model/conformance/vectors.txt");
const OWNER: &str = "owner";

fn classify(error: &dyn std::error::Error) -> String {
    let message = error.to_string();
    let class = if message.contains("revision conflict") {
        "conflict"
    } else if message.contains("not the authority") {
        "denied"
    } else if message.contains("not found")
        || message.contains("no rows")
        || message.contains("unknown")
        || message.contains("absent")
    {
        "notfound"
    } else if message.contains("invalid") {
        "invalid"
    } else {
        "rejected"
    };
    format!("err {class}")
}

struct Host {
    store: Option<mbos::Store>,
    path: PathBuf,
    snapshots: BTreeMap<String, ()>,
}

impl Host {
    fn new(scenario: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "mbos-conformance-{}-{scenario}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let store = mbos::Store::open(&path).unwrap();
        Self {
            store: Some(store),
            path,
            snapshots: BTreeMap::new(),
        }
    }

    fn store(&mut self) -> &mut mbos::Store {
        self.store.as_mut().expect("store used after tamper")
    }

    fn id(name: &str) -> String {
        format!("conf-{name}")
    }

    fn name(id: &str) -> &str {
        id.strip_prefix("conf-").unwrap_or(id)
    }

    /// Current document payload, or a fresh one when the object is missing
    /// (so the store itself decides whether the write is a create or a
    /// revision conflict).
    fn payload(&mut self, name: &str, text: Option<&str>) -> Value {
        let mut payload = match self.store().get(&Self::id(name), None) {
            Ok((_, _, payload)) => payload,
            Err(_) => json!({"text": "", "refs": []}),
        };
        if let Some(text) = text {
            payload["text"] = json!(text);
        }
        payload
    }

    fn put(&mut self, name: &str, base: i64, payload: Value, actor: &str) -> String {
        match self
            .store()
            .put(&Self::id(name), "document", base, payload, actor)
        {
            Ok(rev) => format!("ok rev={rev}"),
            Err(e) => classify(&*e),
        }
    }

    fn resolve_value(doc: &Value) -> String {
        match doc["resolved"].as_array().and_then(|r| r.first()) {
            Some(r) => format!(
                "ok text={} rev={}",
                r["value"].as_str().unwrap_or_default(),
                r["rev"]
            ),
            None => "ok none".to_owned(),
        }
    }

    fn run(&mut self, tokens: &[&str]) -> String {
        match tokens {
            ["create", name, text] => {
                let payload = json!({"text": text, "refs": []});
                self.put(name, 0, payload, OWNER)
            }
            ["revise", name, base, text] => {
                let payload = self.payload(name, Some(text));
                self.put(name, parse(base, "base="), payload, OWNER)
            }
            ["revise-as", actor, name, base, text] => {
                let payload = self.payload(name, Some(text));
                self.put(name, parse(base, "base="), payload, actor)
            }
            ["restore", name, rev, base] => {
                match self.store().restore(
                    &Self::id(name),
                    parse(rev, "rev="),
                    parse(base, "base="),
                    OWNER,
                ) {
                    Ok(rev) => format!("ok rev={rev}"),
                    Err(e) => classify(&*e),
                }
            }
            ["link", name, base, "live", target] => {
                let mut payload = self.payload(name, None);
                payload["refs"] = json!([{"id": Self::id(target), "field": "text", "rev": null}]);
                self.put(name, parse(base, "base="), payload, OWNER)
            }
            ["link", name, base, "pin", target] => {
                let (target, pin) = target.split_once('@').expect("pin target@rev");
                let mut payload = self.payload(name, None);
                payload["refs"] = json!([{
                    "id": Self::id(target),
                    "field": "text",
                    "rev": pin.parse::<i64>().expect("pin revision"),
                }]);
                self.put(name, parse(base, "base="), payload, OWNER)
            }
            ["unlink", name, base] => {
                let mut payload = self.payload(name, None);
                payload["refs"] = json!([]);
                self.put(name, parse(base, "base="), payload, OWNER)
            }
            ["get", target] => match target.split_once('@') {
                Some((name, rev)) => {
                    match self
                        .store()
                        .get(&Self::id(name), Some(rev.parse().expect("revision")))
                    {
                        Ok((_, _, payload)) => {
                            format!("ok text={}", payload["text"].as_str().unwrap_or_default())
                        }
                        Err(e) => classify(&*e),
                    }
                }
                None => match self.store().get(&Self::id(target), None) {
                    Ok((rev, _, payload)) => format!(
                        "ok rev={rev} text={}",
                        payload["text"].as_str().unwrap_or_default()
                    ),
                    Err(e) => classify(&*e),
                },
            },
            ["resolve", name] => match self.store().resolve(&Self::id(name)) {
                Ok(doc) => Self::resolve_value(&doc),
                Err(e) => classify(&*e),
            },
            ["impact", name] => match self.store().impact(&Self::id(name)) {
                Ok(ids) => {
                    let mut names: Vec<&str> = ids.iter().map(|id| Self::name(id)).collect();
                    names.sort_unstable();
                    if names.is_empty() {
                        "ok impact=-".to_owned()
                    } else {
                        format!("ok impact={}", names.join(","))
                    }
                }
                Err(e) => classify(&*e),
            },
            ["snapshot", name] => match self.store().baseline(name, OWNER) {
                Ok(_) => {
                    self.snapshots.insert((*name).to_owned(), ());
                    "ok".to_owned()
                }
                Err(e) => classify(&*e),
            },
            ["resolve-at", snapshot, name] => {
                match self.store().resolve_at(&Self::id(name), Some(snapshot)) {
                    Ok(doc) => Self::resolve_value(&doc),
                    Err(e) => classify(&*e),
                }
            }
            ["replay"] => {
                let verified = self.store().verify();
                let mut fresh = mbos::Store::open(":memory:").unwrap();
                let replayed = self.store().replay(&mut fresh);
                match (verified, replayed) {
                    (Ok(_), Ok(_))
                        if fresh.list().unwrap() == self.store().list().unwrap()
                            && fresh.head().unwrap() == self.store().head().unwrap() =>
                    {
                        "ok".to_owned()
                    }
                    (Err(e), _) => classify(&*e),
                    (_, Err(e)) => classify(&*e),
                    _ => "err rejected".to_owned(),
                }
            }
            ["tamper"] => {
                // Corrupt the first journal record behind the store's back;
                // verification must refuse the broken hash chain.
                drop(self.store.take());
                let connection = rusqlite::Connection::open(&self.path).unwrap();
                connection
                    .execute(
                        "UPDATE journal SET record = substr(record, 1, 20) || 'X' \
                         || substr(record, 22) WHERE seq = 1",
                        [],
                    )
                    .unwrap();
                drop(connection);
                let reopened = mbos::Store::open(&self.path).unwrap();
                match reopened.verify() {
                    Ok(_) => "ok".to_owned(),
                    Err(e) => classify(&*e),
                }
            }
            ["transfer", name, base, to] => {
                let to = to.strip_prefix("to=").expect("to=actor");
                match self
                    .store()
                    .transfer(&Self::id(name), parse(base, "base="), to, OWNER)
                {
                    Ok(rev) => format!("ok rev={rev}"),
                    Err(e) => classify(&*e),
                }
            }
            _ => panic!("unknown conformance operation: {}", tokens.join(" ")),
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        drop(self.store.take());
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(self.path.with_extension("db-wal"));
        let _ = std::fs::remove_file(self.path.with_extension("db-shm"));
    }
}

fn parse(token: &str, prefix: &str) -> i64 {
    token
        .strip_prefix(prefix)
        .unwrap_or_else(|| panic!("expected {prefix}N, got {token}"))
        .parse()
        .unwrap_or_else(|_| panic!("expected {prefix}N, got {token}"))
}

/// The expectation for this side: a plain outcome, or the `host:` part of
/// a per-side `host:... arm64:...` documented divergence.
fn expected<'a>(expectation: &'a str, side: &str) -> &'a str {
    if let Some(rest) = expectation.strip_prefix(&format!("{side}:")) {
        let other = if side == "host" { " arm64:" } else { " host:" };
        return rest.split(other).next().unwrap_or(rest).trim();
    }
    if let Some((_, rest)) = expectation.split_once(&format!(" {side}:")) {
        return rest.trim();
    }
    expectation
}

fn matches(actual: &str, expectation: &str) -> bool {
    expectation == actual || (expectation == "err rejected" && actual.starts_with("err "))
}

#[test]
fn shared_conformance_vectors() {
    let mut host: Option<Host> = None;
    let mut checked = 0usize;
    for (index, raw) in VECTORS.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(scenario) = line.strip_prefix("scenario ") {
            host = Some(Host::new(scenario.trim()));
            continue;
        }
        let (operation, expectation) = line
            .split_once(" => ")
            .unwrap_or_else(|| panic!("line {}: missing => in {line:?}", index + 1));
        let tokens: Vec<&str> = operation.split_whitespace().collect();
        let actual = host
            .as_mut()
            .expect("operation before first scenario")
            .run(&tokens);
        let want = expected(expectation, "host");
        assert!(
            matches(&actual, want),
            "line {}: {operation:?} expected {want:?}, got {actual:?}",
            index + 1
        );
        checked += 1;
    }
    assert!(checked > 300, "only {checked} conformance lines checked");
}

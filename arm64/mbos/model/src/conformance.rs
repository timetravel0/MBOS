//! ARM64 runner for the shared host <-> ARM64 conformance vectors.
//! The same file is executed against the host `Store` by
//! `tests/conformance.rs` at the repository root; see
//! `conformance/README.md` in this crate for the DSL and the documented
//! divergences encoded as per-side expectations. This module is
//! `cfg(test)` only, so the staged-workspace job
//! (`cargo test -p mbos-model --lib`) executes it.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::Error;
use crate::graph;
use crate::journal::{self, Digest, HEADER};
use crate::semantic::{self, Properties, Reference, Value};
use crate::store::{Change, Record, Store};

const VECTORS: &str = include_str!("../conformance/vectors.txt");
const OWNER: u32 = 2;
const OTHER: u32 = 3;
const MISSING: u64 = 9999;

fn class(error: Error) -> String {
    let class = match error {
        Error::Conflict => "conflict",
        Error::NotFound => "notfound",
        Error::Denied => "denied",
        Error::Malformed => "malformed",
        Error::Exhausted => "exhausted",
        Error::Unavailable => "unavailable",
    };
    alloc::format!("err {class}")
}

struct Arm {
    store: Store,
    journal: Vec<u8>,
    head: Digest,
    ids: BTreeMap<String, u64>,
    snapshots: BTreeMap<String, Digest>,
}

impl Arm {
    fn new() -> Self {
        Self {
            store: Store::default(),
            journal: Vec::new(),
            head: [0; 32],
            ids: BTreeMap::new(),
            snapshots: BTreeMap::new(),
        }
    }

    fn id(&self, name: &str) -> u64 {
        self.ids.get(name).copied().unwrap_or(MISSING)
    }

    fn name(&self, id: u64) -> String {
        self.ids
            .iter()
            .find(|(_, value)| **value == id)
            .map(|(name, _)| name.clone())
            .unwrap_or_else(|| alloc::format!("{id}"))
    }

    /// Apply one record and, only if the store accepts it, append its
    /// journal frame: the journal therefore holds exactly the accepted
    /// history, as the service would write it.
    fn apply(&mut self, principal: u32, change: Change) -> String {
        let record = Record {
            stamp: None,
            principal,
            change,
        };
        let (frame, head) = journal::frame(&self.head, &record);
        match self.store.apply(record) {
            Ok((_, rev)) => {
                self.journal.extend(frame);
                self.head = head;
                alloc::format!("ok rev={rev}")
            }
            Err(e) => class(e),
        }
    }

    fn properties_with_link(&self, name: &str, link: Option<Reference>) -> Properties {
        let mut properties = self
            .store
            .get(self.id(name))
            .map(|object| object.latest().properties.clone())
            .unwrap_or_default();
        match link {
            Some(reference) => {
                properties.insert("link".to_string(), Value::Reference(reference));
            }
            None => {
                properties.remove("link");
            }
        }
        properties
    }

    fn resolve_in(&self, store: &Store, name: &str) -> String {
        let Some(object) = store.get(self.id(name)) else {
            return class(Error::NotFound);
        };
        let Some(Value::Reference(reference)) = object.latest().properties.get("link") else {
            return "ok none".to_string();
        };
        match semantic::resolve(store, *reference) {
            Ok((rev, revision)) => alloc::format!("ok text={} rev={rev}", revision.text),
            Err(e) => class(e),
        }
    }

    fn run(&mut self, tokens: &[&str]) -> String {
        match tokens {
            ["create", name, text] => {
                let id = self
                    .ids
                    .get(*name)
                    .copied()
                    .unwrap_or_else(|| self.store.next_id());
                let outcome = self.apply(
                    OWNER,
                    Change::Create {
                        id,
                        name: (*name).to_string(),
                        text: (*text).to_string(),
                    },
                );
                if outcome.starts_with("ok ") {
                    self.ids.insert((*name).to_string(), id);
                }
                outcome
            }
            ["revise", name, base, text] => self.apply(
                OWNER,
                Change::Revise {
                    id: self.id(name),
                    base: parse(base, "base="),
                    text: (*text).to_string(),
                    restored_from: 0,
                },
            ),
            ["revise-as", actor, name, base, text] => self.apply(
                if *actor == "owner" { OWNER } else { OTHER },
                Change::Revise {
                    id: self.id(name),
                    base: parse(base, "base="),
                    text: (*text).to_string(),
                    restored_from: 0,
                },
            ),
            ["restore", name, rev, base] => {
                let rev = parse(rev, "rev=");
                if rev == 0 {
                    // restored_from = 0 is the sentinel for an ordinary
                    // revise, so restoring revision 0 is not expressible.
                    return "err unsupported".to_string();
                }
                let text = self
                    .store
                    .get(self.id(name))
                    .and_then(|object| object.at(rev))
                    .map(|revision| revision.text.as_str().to_string())
                    .unwrap_or_else(|| "?".to_string());
                self.apply(
                    OWNER,
                    Change::Revise {
                        id: self.id(name),
                        base: parse(base, "base="),
                        text,
                        restored_from: rev,
                    },
                )
            }
            ["link", name, base, "live", target] => {
                let properties = self.properties_with_link(
                    name,
                    Some(Reference {
                        id: self.id(target),
                        revision: 0,
                    }),
                );
                self.apply(
                    OWNER,
                    Change::Properties {
                        id: self.id(name),
                        base: parse(base, "base="),
                        properties,
                    },
                )
            }
            ["link", name, base, "pin", target] => {
                let (target, pin) = target.split_once('@').expect("pin target@rev");
                let properties = self.properties_with_link(
                    name,
                    Some(Reference {
                        id: self.id(target),
                        revision: pin.parse().expect("pin revision"),
                    }),
                );
                self.apply(
                    OWNER,
                    Change::Properties {
                        id: self.id(name),
                        base: parse(base, "base="),
                        properties,
                    },
                )
            }
            ["unlink", name, base] => {
                let properties = self.properties_with_link(name, None);
                self.apply(
                    OWNER,
                    Change::Properties {
                        id: self.id(name),
                        base: parse(base, "base="),
                        properties,
                    },
                )
            }
            ["get", target] => match target.split_once('@') {
                Some((name, rev)) => {
                    let rev: u64 = rev.parse().expect("revision");
                    match self
                        .store
                        .get(self.id(name))
                        .and_then(|object| object.at(rev))
                    {
                        Some(revision) => alloc::format!("ok text={}", revision.text),
                        None => class(Error::NotFound),
                    }
                }
                None => match self.store.get(self.id(target)) {
                    Some(object) => {
                        alloc::format!("ok rev={} text={}", object.revision(), object.latest().text)
                    }
                    None => class(Error::NotFound),
                },
            },
            ["resolve", name] => self.resolve_in(&self.store, name),
            ["impact", name] => match graph::impact(&self.store, self.id(name), |_| true) {
                Ok(hits) => {
                    let mut names: Vec<String> = hits.iter().map(|hit| self.name(hit.id)).collect();
                    names.sort();
                    if names.is_empty() {
                        "ok impact=-".to_string()
                    } else {
                        alloc::format!("ok impact={}", names.join(","))
                    }
                }
                Err(e) => class(e),
            },
            ["snapshot", name] => {
                // A snapshot here is a journal head, replayed exactly by
                // resolve-at; naming it is runner bookkeeping, not a record.
                self.snapshots.insert((*name).to_string(), self.head);
                "ok".to_string()
            }
            ["resolve-at", snapshot, name] => {
                let Some(head) = self.snapshots.get(*snapshot) else {
                    return class(Error::NotFound);
                };
                match journal::replay_at(&self.journal, head) {
                    Ok(replayed) => self.resolve_in(&replayed.store, name),
                    Err(corrupt) => class(corrupt.error),
                }
            }
            ["replay"] => match journal::replay(&self.journal) {
                Ok(replayed)
                    if replayed.store == self.store
                        && replayed.head == self.head
                        && replayed.torn == 0 =>
                {
                    "ok".to_string()
                }
                Ok(_) => "err rejected".to_string(),
                Err(corrupt) => class(corrupt.error),
            },
            ["tamper"] => {
                // Damage the first frame's body; more frames follow, so
                // this is corruption, never a torn tail.
                self.journal[HEADER + 2] ^= 0x40;
                match journal::replay(&self.journal) {
                    Ok(_) => "ok".to_string(),
                    Err(corrupt) => class(corrupt.error),
                }
            }
            ["transfer", ..] => "err unsupported".to_string(),
            _ => panic!("unknown conformance operation: {}", tokens.join(" ")),
        }
    }
}

fn parse(token: &str, prefix: &str) -> u64 {
    token
        .strip_prefix(prefix)
        .unwrap_or_else(|| panic!("expected {prefix}N, got {token}"))
        .parse()
        .unwrap_or_else(|_| panic!("expected {prefix}N, got {token}"))
}

/// The expectation for this side: a plain outcome, or the `arm64:` part
/// of a per-side `host:... arm64:...` documented divergence.
fn expected<'a>(expectation: &'a str, side: &str) -> &'a str {
    if let Some(rest) = expectation.strip_prefix(&alloc::format!("{side}:")) {
        let other = if side == "host" { " arm64:" } else { " host:" };
        return rest.split(other).next().unwrap_or(rest).trim();
    }
    if let Some((_, rest)) = expectation.split_once(&alloc::format!(" {side}:")) {
        return rest.trim();
    }
    expectation
}

fn matches(actual: &str, expectation: &str) -> bool {
    expectation == actual || (expectation == "err rejected" && actual.starts_with("err "))
}

#[test]
fn shared_conformance_vectors() {
    let mut arm: Option<Arm> = None;
    let mut checked = 0usize;
    for (index, raw) in VECTORS.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(scenario) = line.strip_prefix("scenario ") {
            let _ = scenario;
            arm = Some(Arm::new());
            continue;
        }
        let (operation, expectation) = line
            .split_once(" => ")
            .unwrap_or_else(|| panic!("line {}: missing => in {line:?}", index + 1));
        let tokens: Vec<&str> = operation.split_whitespace().collect();
        let actual = arm
            .as_mut()
            .expect("operation before first scenario")
            .run(&tokens);
        let want = expected(expectation, "arm64");
        assert!(
            matches(&actual, want),
            "line {}: {operation:?} expected {want:?}, got {actual:?}",
            index + 1
        );
        checked += 1;
    }
    assert!(checked > 300, "only {checked} conformance lines checked");
}

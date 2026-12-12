//! Traceability over a verified snapshot. A live reference resolves at the
//! selected journal baseline, not at the present time. A pinned reference
//! always names the same revision. Every returned edge has readable endpoints.
use crate::{
    Error,
    semantic::{Reference, Value},
    store::Store,
};
use alloc::{string::String, vec::Vec};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Property(String),
    Schema,
    RestoredFrom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub source: Reference,
    pub target: Reference,
    pub resolved_revision: u64,
    pub principal: u32,
    pub relation: Relation,
}

/// Trace one immutable source revision using the target state in this snapshot.
/// To reconstruct what was visible at a past commit, use journal::replay_at.
pub fn outgoing(
    store: &Store,
    source: Reference,
    readable: impl Fn(u64) -> bool,
) -> Result<Vec<Edge>, Error> {
    if !readable(source.id) {
        return Err(Error::Denied);
    }
    let (number, rev) = crate::semantic::resolve(store, source)?;
    let source = Reference {
        id: source.id,
        revision: number,
    };
    let mut edges = Vec::new();
    let mut add = |target: Reference, relation| -> Result<(), Error> {
        if readable(target.id) {
            let (resolved_revision, _) = crate::semantic::resolve(store, target)?;
            edges.push(Edge {
                source,
                target,
                resolved_revision,
                principal: rev.principal,
                relation,
            });
        }
        Ok(())
    };
    for (key, value) in &rev.properties {
        if let Value::Reference(reference) = value {
            add(*reference, Relation::Property(key.clone()))?;
        }
    }
    if let Some(binding) = rev.binding {
        add(binding, Relation::Schema)?;
    }
    if rev.restored_from != 0 {
        add(
            Reference {
                id: source.id,
                revision: rev.restored_from,
            },
            Relation::RestoredFrom,
        )?;
    }
    Ok(edges)
}

/// Incoming edges from current source revisions at the selected baseline.
/// If target.revision is nonzero, match the exact resolved revision.
pub fn incoming(
    store: &Store,
    target: Reference,
    readable: impl Fn(u64) -> bool,
) -> Result<Vec<Edge>, Error> {
    if !readable(target.id) {
        return Err(Error::Denied);
    }
    crate::semantic::resolve(store, target)?;
    let mut result = Vec::new();
    for &id in store.objects.keys() {
        if !readable(id) {
            continue;
        }
        result.extend(
            outgoing(store, Reference { id, revision: 0 }, &readable)?
                .into_iter()
                .filter(|e| {
                    e.target.id == target.id
                        && (target.revision == 0 || e.resolved_revision == target.revision)
                }),
        );
        // Bounded by the reply, not by the store: no list longer than one reply is built.
        if result.len() > crate::proto::MAX_ENTRIES {
            return Err(Error::Exhausted);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal,
        semantic::Properties,
        store::{Change, Record},
    };
    #[test]
    fn historical_baseline_resolves_live_and_pinned_bidirectionally() {
        let mut bytes = Vec::new();
        let mut head = [0; 32];
        let mut heads = Vec::new();
        for change in [
            Change::Create {
                id: 1,
                name: "Contact".into(),
                text: "old".into(),
            },
            Change::Create {
                id: 2,
                name: "Agenda".into(),
                text: "".into(),
            },
            Change::Properties {
                id: 2,
                base: 1,
                properties: Properties::from([
                    (
                        "live".into(),
                        Value::Reference(Reference { id: 1, revision: 0 }),
                    ),
                    (
                        "pinned".into(),
                        Value::Reference(Reference { id: 1, revision: 1 }),
                    ),
                ]),
            },
            Change::Revise {
                id: 1,
                base: 1,
                text: "new".into(),
                restored_from: 0,
            },
        ] {
            let (frame, next) = journal::frame(
                &head,
                &Record {
                    stamp: None,
                    principal: 7,
                    change,
                },
            );
            bytes.extend(frame);
            head = next;
            heads.push(head);
        }
        let old = journal::replay_at(&bytes, &heads[2]).unwrap();
        let now = journal::replay_at(&bytes, &heads[3]).unwrap();
        let source = Reference { id: 2, revision: 0 };
        let old_edges = outgoing(&old.store, source, |_| true).unwrap();
        let now_edges = outgoing(&now.store, source, |_| true).unwrap();
        assert_eq!(
            old_edges
                .iter()
                .map(|e| e.resolved_revision)
                .collect::<Vec<_>>(),
            alloc::vec![1, 1]
        );
        assert_eq!(
            now_edges
                .iter()
                .map(|e| e.resolved_revision)
                .collect::<Vec<_>>(),
            alloc::vec![2, 1]
        );
        assert!(
            now_edges
                .iter()
                .all(|e| e.principal == 7 && e.source.revision == 2)
        );
        assert_eq!(
            incoming(&now.store, Reference { id: 1, revision: 1 }, |_| true)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            incoming(&now.store, Reference { id: 1, revision: 0 }, |_| true).unwrap(),
            now_edges
        );
        assert!(
            outgoing(&now.store, source, |id| id != 1)
                .unwrap()
                .is_empty()
        );
        assert!(
            incoming(&now.store, Reference { id: 1, revision: 0 }, |id| id != 2)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            journal::replay_at(&bytes, &[99; 32]).unwrap_err().error,
            Error::NotFound
        );
    }
}

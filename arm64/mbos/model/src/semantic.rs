//! Typed properties and direct references, stored in immutable document revisions.
//! No I/O or independent store. Dynamic schemas are a later layer.
use crate::{
    Error,
    codec::{Reader, Writer},
    store::Store,
};
use alloc::{collections::BTreeMap, string::String};

pub const MAX_PROPERTIES: usize = 32;
pub const MAX_KEY: usize = 64;
pub const MAX_VALUE: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reference {
    pub id: u64,
    /// 0 = live, positive = exact immutable content revision.
    pub revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Reference(Reference),
}

pub type Properties = BTreeMap<String, Value>;

pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Read/write and visibility policy belong to the caller; this checks structural
/// validity identically on commit and replay.
pub fn validate(store: &Store, properties: &Properties) -> Result<(), Error> {
    if properties.len() > MAX_PROPERTIES {
        return Err(Error::Malformed);
    }
    for (key, value) in properties {
        if !valid_key(key) {
            return Err(Error::Malformed);
        }
        match value {
            Value::Text(s) if s.len() > MAX_VALUE => return Err(Error::Malformed),
            Value::Reference(r) => {
                resolve(store, *r)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Resolves a single hop, never recursively traverses a graph.
pub fn resolve(
    store: &Store,
    reference: Reference,
) -> Result<(u64, &crate::store::Revision), Error> {
    let object = store.get(reference.id).ok_or(Error::NotFound)?;
    let rev = if reference.revision == 0 {
        object.revision()
    } else {
        reference.revision
    };
    Ok((rev, object.at(rev).ok_or(Error::NotFound)?))
}

pub fn encode(properties: &Properties, w: &mut Writer) {
    w.u32(properties.len() as u32);
    for (key, value) in properties {
        w.str(key);
        match value {
            Value::Text(s) => w.u8(1).str(s),
            Value::Integer(n) => w.u8(2).u64(*n as u64),
            Value::Boolean(b) => w.u8(3).u8(*b as u8),
            Value::Reference(r) => w.u8(4).u64(r.id).u64(r.revision),
        };
    }
}

pub fn decode(r: &mut Reader) -> Result<Properties, Error> {
    let n = r.u32()? as usize;
    if n > MAX_PROPERTIES {
        return Err(Error::Malformed);
    }
    let mut properties = Properties::new();
    for _ in 0..n {
        let key = r.str(MAX_KEY)?;
        let value = match r.u8()? {
            1 => Value::Text(r.str(MAX_VALUE)?),
            2 => Value::Integer(r.u64()? as i64),
            3 => match r.u8()? {
                0 => Value::Boolean(false),
                1 => Value::Boolean(true),
                _ => return Err(Error::Malformed),
            },
            4 => Value::Reference(Reference {
                id: r.u64()?,
                revision: r.u64()?,
            }),
            _ => return Err(Error::Malformed),
        };
        if !valid_key(&key) || properties.insert(key, value).is_some() {
            return Err(Error::Malformed);
        }
    }
    Ok(properties)
}

/// Direct live dependents of a changed object. Pinned edges do not propagate
/// changes. The caller must filter both endpoints through its read policy.
pub fn direct_impact(store: &Store, target: u64) -> impl Iterator<Item = u64> + '_ {
    store.objects.iter().filter_map(move |(&id, object)| {
        object
            .latest()
            .properties
            .values()
            .any(|v| matches!(v, Value::Reference(r) if r.id == target && r.revision == 0))
            .then_some(id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal,
        store::{Change, Record},
    };
    fn record(change: Change) -> Record {
        Record {
            stamp: None,
            principal: 2,
            change,
        }
    }
    fn create(id: u64, text: &str) -> Record {
        record(Change::Create {
            id,
            name: "Note".into(),
            text: text.into(),
        })
    }
    fn refs() -> Properties {
        Properties::from([
            (
                "live".into(),
                Value::Reference(Reference { id: 1, revision: 0 }),
            ),
            (
                "pinned".into(),
                Value::Reference(Reference { id: 1, revision: 1 }),
            ),
            ("count".into(), Value::Integer(-3)),
            ("done".into(), Value::Boolean(true)),
        ])
    }
    #[test]
    fn same_journal_replays_typed_references_and_legacy_records() {
        let mut store = Store::default();
        let mut bytes = alloc::vec::Vec::new();
        let mut head = [0; 32];
        for rec in [
            create(1, "old"),
            create(2, "links"),
            record(Change::Properties {
                id: 2,
                base: 1,
                properties: refs(),
            }),
            record(Change::Revise {
                id: 1,
                base: 1,
                text: "new".into(),
                restored_from: 0,
            }),
            record(Change::Revise {
                id: 2,
                base: 2,
                text: "edited".into(),
                restored_from: 0,
            }),
        ] {
            assert_eq!(Record::decode(&rec.encode()), Ok(rec.clone()));
            let (frame, next) = journal::frame(&head, &rec);
            bytes.extend(frame);
            head = next;
            store.apply(rec).unwrap();
        }
        let recovered = journal::replay(&bytes).unwrap();
        assert_eq!(recovered.store, store);
        assert_eq!(recovered.head, head);
        let o = store.get(2).unwrap();
        assert!(o.at(1).unwrap().properties.is_empty());
        assert_eq!(o.at(2).unwrap().properties, refs());
        assert_eq!(o.latest().properties, refs());
        assert_eq!(
            resolve(&store, Reference { id: 1, revision: 0 })
                .unwrap()
                .1
                .text
                .as_str(),
            "new"
        );
        assert_eq!(
            resolve(&store, Reference { id: 1, revision: 1 })
                .unwrap()
                .1
                .text
                .as_str(),
            "old"
        );
        assert_eq!(
            direct_impact(&store, 1).collect::<alloc::vec::Vec<_>>(),
            alloc::vec![2]
        );
        store
            .apply(record(Change::Properties {
                id: 2,
                base: 3,
                properties: Properties::from([(
                    "pinned".into(),
                    Value::Reference(Reference { id: 1, revision: 1 }),
                )]),
            }))
            .unwrap();
        assert_eq!(direct_impact(&store, 1).count(), 0);
    }
    #[test]
    fn stale_or_dangling_properties_never_mutate_store() {
        let mut store = Store::default();
        store.apply(create(1, "x")).unwrap();
        for (base, properties, expected) in [
            (0, Properties::new(), Error::Conflict),
            (
                1,
                Properties::from([(
                    "bad".into(),
                    Value::Reference(Reference { id: 9, revision: 0 }),
                )]),
                Error::NotFound,
            ),
            (
                1,
                Properties::from([(
                    "bad".into(),
                    Value::Reference(Reference { id: 1, revision: 2 }),
                )]),
                Error::NotFound,
            ),
            (
                1,
                Properties::from([("".into(), Value::Boolean(true))]),
                Error::Malformed,
            ),
        ] {
            let rec = record(Change::Properties {
                id: 1,
                base,
                properties,
            });
            assert_eq!(store.apply(rec), Err(expected));
            assert_eq!(store.get(1).unwrap().revision(), 1);
        }
    }
    #[test]
    fn replay_rejects_hash_valid_but_invalid_semantics() {
        let (mut bytes, head) = journal::frame(&[0; 32], &create(1, "x"));
        let rec = record(Change::Properties {
            id: 1,
            base: 1,
            properties: Properties::from([(
                "missing".into(),
                Value::Reference(Reference {
                    id: 99,
                    revision: 0,
                }),
            )]),
        });
        bytes.extend(journal::frame(&head, &rec).0);
        assert_eq!(journal::replay(&bytes).unwrap_err().error, Error::NotFound);
    }
}

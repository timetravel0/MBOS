//! Documents with stable identity and immutable revisions. The store is a projection: it is
//! rebuilt only by applying journal records in order, and [`Store::check`] decides whether a
//! record may be applied (the same rule for a new commit and for replay).
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::codec::{Reader, Writer};
use crate::{Error, MAX_NAME, MAX_TEXT};

/// One journal record: who changed what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub principal: u32,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// A new object; `id` is the next unused identity.
    Create { id: u64, name: String, text: String },
    /// A new revision on top of revision `base` (the current one). `restored_from` is 0, or
    /// the earlier revision whose text this one repeats.
    Revise {
        id: u64,
        base: u64,
        text: String,
        restored_from: u64,
    },
}

const CREATE: u8 = 1;
const REVISE: u8 = 2;

impl Record {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.u32(self.principal);
        match &self.change {
            Change::Create { id, name, text } => w.u8(CREATE).u64(*id).str(name).str(text),
            Change::Revise {
                id,
                base,
                text,
                restored_from,
            } => w
                .u8(REVISE)
                .u64(*id)
                .u64(*base)
                .u64(*restored_from)
                .str(text),
        };
        w.0
    }

    pub fn decode(b: &[u8]) -> Result<Record, Error> {
        let mut r = Reader(b);
        let principal = r.u32()?;
        let change = match r.u8()? {
            CREATE => Change::Create {
                id: r.u64()?,
                name: r.str(MAX_NAME)?,
                text: r.str(MAX_TEXT)?,
            },
            REVISE => {
                let (id, base, restored_from) = (r.u64()?, r.u64()?, r.u64()?);
                Change::Revise {
                    id,
                    base,
                    restored_from,
                    text: r.str(MAX_TEXT)?,
                }
            }
            _ => return Err(Error::Malformed),
        };
        r.end()?;
        Ok(Record { principal, change })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub principal: u32,
    pub restored_from: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    pub name: String,
    /// Revision `n` is `revisions[n - 1]`; never empty, never rewritten.
    pub revisions: Vec<Revision>,
}

impl Object {
    pub fn revision(&self) -> u64 {
        self.revisions.len() as u64
    }
    pub fn at(&self, rev: u64) -> Option<&Revision> {
        rev.checked_sub(1)
            .and_then(|i| self.revisions.get(i as usize))
    }
    pub fn latest(&self) -> &Revision {
        &self.revisions[self.revisions.len() - 1]
    }
}

/// A displayable name: 1..=`MAX_NAME` bytes, no control characters, not only spaces.
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control)
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Store {
    pub objects: BTreeMap<u64, Object>,
}

impl Store {
    /// The identity the next created object gets (identities are never reused).
    pub fn next_id(&self) -> u64 {
        self.objects.keys().next_back().map_or(1, |k| k + 1)
    }

    pub fn get(&self, id: u64) -> Option<&Object> {
        self.objects.get(&id)
    }

    /// Whether `rec` is a valid next record.
    pub fn check(&self, rec: &Record) -> Result<(), Error> {
        if rec.principal == 0 {
            return Err(Error::Malformed);
        }
        match &rec.change {
            Change::Create { id, name, text } => {
                if *id != self.next_id() || !valid_name(name) || text.len() > MAX_TEXT {
                    return Err(Error::Malformed);
                }
            }
            Change::Revise {
                id,
                base,
                text,
                restored_from,
            } => {
                let o = self.get(*id).ok_or(Error::NotFound)?;
                if *base != o.revision() {
                    return Err(Error::Conflict);
                }
                if text.len() > MAX_TEXT || base.checked_add(1).is_none() {
                    return Err(Error::Malformed);
                }
                if *restored_from != 0 && o.at(*restored_from).is_none_or(|r| r.text != *text) {
                    return Err(Error::Malformed);
                }
            }
        }
        Ok(())
    }

    /// Checks and applies `rec`; returns the object and its new revision.
    pub fn apply(&mut self, rec: Record) -> Result<(u64, u64), Error> {
        self.check(&rec)?;
        let principal = rec.principal;
        Ok(match rec.change {
            Change::Create { id, name, text } => {
                let revisions = alloc::vec![Revision {
                    principal,
                    restored_from: 0,
                    text
                }];
                self.objects.insert(id, Object { name, revisions });
                (id, 1)
            }
            Change::Revise {
                id,
                text,
                restored_from,
                ..
            } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                o.revisions.push(Revision {
                    principal,
                    restored_from,
                    text,
                });
                (id, o.revision())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(id: u64, name: &str, text: &str) -> Record {
        Record {
            principal: 1,
            change: Change::Create {
                id,
                name: name.into(),
                text: text.into(),
            },
        }
    }
    fn revise(id: u64, base: u64, text: &str, from: u64) -> Record {
        Record {
            principal: 2,
            change: Change::Revise {
                id,
                base,
                text: text.into(),
                restored_from: from,
            },
        }
    }

    #[test]
    fn records_round_trip_and_reject_trailing_or_unknown_bytes() {
        for r in [
            create(1, "Note", "Caffè"),
            revise(1, 1, "", 0),
            revise(9, 3, "x", 2),
        ] {
            let b = r.encode();
            assert_eq!(Record::decode(&b), Ok(r));
            let mut longer = b.clone();
            longer.push(0);
            assert_eq!(Record::decode(&longer), Err(Error::Malformed));
            assert_eq!(Record::decode(&b[..b.len() - 1]), Err(Error::Malformed));
        }
        let mut bad = create(1, "a", "b").encode();
        bad[4] = 9;
        assert_eq!(Record::decode(&bad), Err(Error::Malformed));
    }

    #[test]
    fn identities_revisions_and_restore() {
        let mut s = Store::default();
        assert_eq!(s.apply(create(1, "Note", "one")), Ok((1, 1)));
        assert_eq!(s.apply(create(1, "Again", "x")), Err(Error::Malformed));
        assert_eq!(s.apply(revise(1, 1, "two", 0)), Ok((1, 2)));
        assert_eq!(s.apply(revise(1, 1, "stale", 0)), Err(Error::Conflict));
        assert_eq!(s.apply(revise(1, 2, "not one", 1)), Err(Error::Malformed));
        assert_eq!(s.apply(revise(1, 2, "one", 1)), Ok((1, 3)));
        assert_eq!(s.apply(revise(2, 0, "none", 0)), Err(Error::NotFound));
        let o = s.get(1).unwrap();
        assert_eq!(o.at(1).unwrap().text, "one");
        assert_eq!(o.latest().restored_from, 1);
        assert_eq!(o.at(2).unwrap().principal, 2);
        assert_eq!(s.next_id(), 2);
    }

    #[test]
    fn names_and_principals() {
        let s = Store::default();
        for n in ["", "   ", "a\nb", &"n".repeat(MAX_NAME + 1)] {
            assert_eq!(s.check(&create(1, n, "")), Err(Error::Malformed), "{n:?}");
        }
        assert_eq!(
            s.check(&Record {
                principal: 0,
                ..create(1, "ok", "")
            }),
            Err(Error::Malformed)
        );
        assert_eq!(s.check(&create(1, &"é".repeat(MAX_NAME / 2), "")), Ok(()));
    }
}

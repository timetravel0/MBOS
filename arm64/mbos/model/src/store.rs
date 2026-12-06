//! Documents with stable identity and immutable revisions. The store is a projection: it is
//! rebuilt only by applying journal records in order, and [`Store::check`] decides whether a
//! record may be applied (the same rule for a new commit and for replay).
//!
//! Besides its text revisions an object has a name, a collection (one label; "" for none)
//! and a trash flag. Changing them ([`Change::Set`]) keeps the identity and the text
//! history; a trashed object is only hidden from ordinary views and can be put back.
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::codec::{Reader, Writer};
use crate::{Error, MAX_NAME, MAX_TEXT, semantic::{self, Properties, Reference}, schema::{self, Schema}};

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
    /// One attribute of an existing object; the last such record wins.
    Set { id: u64, field: Field },
    /// Replace the typed properties in a new immutable revision.
    Properties { id: u64, base: u64, properties: Properties },
    DefineSchema { id: u64, base: u64, schema: Schema },
    BindSchema { id: u64, base: u64, binding: Reference, properties: Properties },
    ApprovedText { id:u64, base:u64, text:String, approver:u32, reason:String, baseline:[u8;32] },
}

/// An object attribute other than its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Name(String),
    /// A collection label, or "" for none.
    Collection(String),
    Trashed(bool),
}

impl Field {
    pub fn encode(&self, w: &mut Writer) {
        match self {
            Field::Name(n) => w.u8(1).str(n),
            Field::Collection(c) => w.u8(2).str(c),
            Field::Trashed(t) => w.u8(3).u8(*t as u8),
        };
    }

    pub fn decode(r: &mut Reader) -> Result<Field, Error> {
        Ok(match r.u8()? {
            1 => Field::Name(r.str(MAX_NAME)?),
            2 => Field::Collection(r.str(MAX_NAME)?),
            3 => match r.u8()? {
                0 => Field::Trashed(false),
                1 => Field::Trashed(true),
                _ => return Err(Error::Malformed),
            },
            _ => return Err(Error::Malformed),
        })
    }

    /// Whether the value may be stored.
    pub fn valid(&self) -> bool {
        match self {
            Field::Name(n) => valid_name(n),
            Field::Collection(c) => c.is_empty() || valid_name(c),
            Field::Trashed(_) => true,
        }
    }
}

const CREATE: u8 = 1;
const REVISE: u8 = 2;
const SET: u8 = 3;
const PROPERTIES: u8 = 4;
const DEFINE_SCHEMA: u8 = 5;
const BIND_SCHEMA: u8 = 6;
const APPROVED_TEXT:u8=7;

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
            Change::ApprovedText { id,base,text,approver,reason,baseline } =>
                w.u8(APPROVED_TEXT).u64(*id).u64(*base).str(text).u32(*approver).str(reason).bytes(baseline),
            Change::DefineSchema { id, base, schema } => {
                w.u8(DEFINE_SCHEMA).u64(*id).u64(*base);
                schema::encode(schema, &mut w);
                &mut w
            }
            Change::BindSchema { id, base, binding, properties } => {
                w.u8(BIND_SCHEMA).u64(*id).u64(*base).u64(binding.id).u64(binding.revision);
                semantic::encode(properties, &mut w);
                &mut w
            }
            Change::Properties { id, base, properties } => {
                w.u8(PROPERTIES).u64(*id).u64(*base);
                semantic::encode(properties, &mut w);
                &mut w
            }
            Change::Set { id, field } => {
                w.u8(SET).u64(*id);
                field.encode(&mut w);
                &mut w
            }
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
            APPROVED_TEXT => Change::ApprovedText { id:r.u64()?,base:r.u64()?,text:r.str(crate::proto::CHUNK)?,approver:r.u32()?,reason:r.str(MAX_NAME)?,baseline:r.bytes(32)?.try_into().map_err(|_|Error::Malformed)? },
            DEFINE_SCHEMA => Change::DefineSchema { id: r.u64()?, base: r.u64()?, schema: schema::decode(&mut r)? },
            BIND_SCHEMA => Change::BindSchema { id: r.u64()?, base: r.u64()?, binding: Reference { id: r.u64()?, revision: r.u64()? }, properties: semantic::decode(&mut r)? },
            PROPERTIES => Change::Properties { id: r.u64()?, base: r.u64()?, properties: semantic::decode(&mut r)? },
            SET => Change::Set {
                id: r.u64()?,
                field: Field::decode(&mut r)?,
            },
            _ => return Err(Error::Malformed),
        };
        r.end()?;
        Ok(Record { principal, change })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval { pub approver:u32, pub reason:String, pub baseline:[u8;32] }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub principal: u32,
    pub approval: Option<Approval>,
    pub restored_from: u64,
    pub text: Rc<String>,
    pub properties: Properties,
    pub schema: Option<Schema>,
    pub binding: Option<Reference>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Object {
    pub name: String,
    pub collection: String,
    pub trashed: bool,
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

    /// Whether the name or the current text contains `query`, ignoring case.
    pub fn matches(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let q = query.to_lowercase();
        self.name.to_lowercase().contains(&q) || self.latest().text.to_lowercase().contains(&q)
    }
}

/// A displayable name: 1..=`MAX_NAME` bytes, no control characters, not only spaces.
pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control)
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Store {
    pub objects: BTreeMap<u64, Object>,
    projected_bytes: usize,
}

// Conservative payload budget; fixed per-revision allowance covers typical metadata,
// not a precise allocator measurement. Prevent tiny records amplifying large text clones.
const MAX_PROJECTED_BYTES:usize=96*1024*1024;
fn revision_cost(text:usize, properties:&Properties, schema:Option<&Schema>)->usize {
    512+text+properties.iter().map(|(key,v)| 128+key.len()+match v {semantic::Value::Text(s)=>s.len(),_=>0}).sum::<usize>()+
        schema.map_or(0,|s|s.keys().map(|k|128+k.len()).sum::<usize>())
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
                if *restored_from != 0 && o.at(*restored_from).is_none_or(|r| r.text.as_str() != text.as_str() || r.schema.is_some() != o.latest().schema.is_some() || r.binding.map(|b| b.id) != o.latest().binding.map(|b| b.id)) {
                    return Err(Error::Malformed);
                }
            }
            Change::ApprovedText { id,base,text,approver,reason,.. } => {
                if *approver==0 || *approver==crate::SYSTEM || *approver==rec.principal ||
                    !valid_name(reason) || text.len()>crate::proto::CHUNK { return Err(Error::Malformed); }
                let o=self.get(*id).ok_or(Error::NotFound)?;
                if *base!=o.revision() { return Err(Error::Conflict); }
            }
            Change::Properties { id, base, properties } => {
                let o = self.get(*id).ok_or(Error::NotFound)?;
                if *base != o.revision() { return Err(Error::Conflict); }
                if o.latest().schema.is_some() { return Err(Error::Malformed); }
                if let Some(binding) = o.latest().binding {
                    schema::validate_instance(self, binding, properties)?;
                } else { semantic::validate(self, properties)?; }
            }
            Change::DefineSchema { id, base, schema } => {
                let o = self.get(*id).ok_or(Error::NotFound)?;
                if *base != o.revision() { return Err(Error::Conflict); }
                if o.latest().binding.is_some() || !o.latest().properties.is_empty() { return Err(Error::Malformed); }
                schema::check(schema)?;
            }
            Change::BindSchema { id, base, binding, properties } => {
                let o = self.get(*id).ok_or(Error::NotFound)?;
                if *base != o.revision() { return Err(Error::Conflict); }
                if o.latest().schema.is_some() || binding.id == *id ||
                    o.latest().binding.is_some_and(|old| old.id != binding.id) {
                    return Err(Error::Malformed);
                }
                schema::validate_instance(self, *binding, properties)?;
            }
            Change::Set { id, field } => {
                self.get(*id).ok_or(Error::NotFound)?;
                if !field.valid() {
                    return Err(Error::Malformed);
                }
            }
        }
        let cost=self.cost(&rec.change)?;
        if self.projected_bytes.checked_add(cost).is_none_or(|n|n>MAX_PROJECTED_BYTES) {
            return Err(Error::Exhausted);
        }
        Ok(())
    }

    fn cost(&self,change:&Change)->Result<usize,Error> {
        let cost=match change {
            Change::Create{text,..}=>512+MAX_NAME*2+text.len(),
            Change::Set{..}=>0, // bounded replacement of name/collection, charged at creation
            Change::Revise{id,text,restored_from,..}=>{
                let o=self.get(*id).ok_or(Error::NotFound)?;
                let rev=if *restored_from==0 {o.latest()} else {o.at(*restored_from).ok_or(Error::NotFound)?};
                revision_cost(if rev.text.as_str()==text.as_str(){0}else{text.len()},&rev.properties,rev.schema.as_ref())
            }
            Change::ApprovedText{id,text,..}=>{
                let rev=self.get(*id).ok_or(Error::NotFound)?.latest();
                revision_cost(if rev.text.as_str()==text.as_str(){0}else{text.len()},&rev.properties,rev.schema.as_ref())+MAX_NAME+64
            }
            Change::Properties{properties,..}|Change::BindSchema{properties,..}=>{
                revision_cost(0,properties,None)
            }
            Change::DefineSchema{schema,..}=>{
                revision_cost(0,&Properties::new(),Some(schema))
            }
        };
        Ok(cost)
    }

    /// Checks and applies `rec`; returns the object and its new revision.
    pub fn apply(&mut self, rec: Record) -> Result<(u64, u64), Error> {
        self.check(&rec)?;
        self.projected_bytes+=self.cost(&rec.change)?;
        let principal = rec.principal;
        Ok(match rec.change {
            Change::Create { id, name, text } => {
                let revisions = alloc::vec![Revision {
                    principal,
                    approval:None,
                    restored_from: 0,
                    text: Rc::new(text),
                    properties: Properties::new(),
                    schema: None,
                    binding: None,
                }];
                self.objects.insert(
                    id,
                    Object {
                        name,
                        collection: String::new(),
                        trashed: false,
                        revisions,
                    },
                );
                (id, 1)
            }
            Change::Revise {
                id,
                text,
                restored_from,
                ..
            } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                let source = if restored_from == 0 { o.latest() } else { o.at(restored_from).ok_or(Error::NotFound)? };
                let text=if source.text.as_str()==text.as_str() {Rc::clone(&source.text)} else {Rc::new(text)};
                let revision = Revision { principal, approval:None, restored_from, text, properties: source.properties.clone(), schema: source.schema.clone(), binding: source.binding };
                o.revisions.push(revision);
                (id, o.revision())
            }
            Change::ApprovedText { id,text,approver,reason,baseline,.. } => {
                let o=self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                let old=o.latest();
                let revision=Revision {principal,approval:Some(Approval{approver,reason,baseline}),restored_from:0,
                    text:if old.text.as_str()==text.as_str(){Rc::clone(&old.text)}else{Rc::new(text)},properties:old.properties.clone(),schema:old.schema.clone(),binding:old.binding};
                o.revisions.push(revision);
                (id,o.revision())
            }
            Change::Properties { id, properties, .. } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                let text = o.latest().text.clone();
                let binding = o.latest().binding;
                o.revisions.push(Revision { principal, approval:None, restored_from: 0, text, properties, schema: None, binding });
                (id, o.revision())
            }
            Change::DefineSchema { id, schema, .. } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                let text = o.latest().text.clone();
                o.revisions.push(Revision { principal, approval:None, restored_from: 0, text, properties: Properties::new(), schema: Some(schema), binding: None });
                (id, o.revision())
            }
            Change::BindSchema { id, binding, properties, .. } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                let text = o.latest().text.clone();
                o.revisions.push(Revision { principal, approval:None, restored_from: 0, text, properties, schema: None, binding: Some(binding) });
                (id, o.revision())
            }
            Change::Set { id, field } => {
                let o = self.objects.get_mut(&id).ok_or(Error::NotFound)?;
                match field {
                    Field::Name(n) => o.name = n,
                    Field::Collection(c) => o.collection = c,
                    Field::Trashed(t) => o.trashed = t,
                }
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
        assert_eq!(o.at(1).unwrap().text.as_str(), "one");
        assert_eq!(o.latest().restored_from, 1);
        assert_eq!(o.at(2).unwrap().principal, 2);
        assert_eq!(s.next_id(), 2);
    }

    fn set(id: u64, field: Field) -> Record {
        Record {
            principal: 3,
            change: Change::Set { id, field },
        }
    }

    #[test]
    fn attributes_change_without_touching_identity_or_history() {
        let mut s = Store::default();
        s.apply(create(1, "Note", "Caffè list")).unwrap();
        s.apply(revise(1, 1, "Caffè and tea", 0)).unwrap();
        for f in [
            Field::Name("Shopping".into()),
            Field::Collection("Home".into()),
            Field::Trashed(true),
        ] {
            let r = set(1, f);
            assert_eq!(Record::decode(&r.encode()), Ok(r.clone()));
            assert_eq!(s.apply(r), Ok((1, 2)));
        }
        let o = s.get(1).unwrap();
        assert_eq!(
            (o.name.as_str(), o.collection.as_str(), o.trashed),
            ("Shopping", "Home", true)
        );
        assert_eq!(o.revisions.len(), 2);
        assert_eq!(s.apply(set(1, Field::Trashed(false))), Ok((1, 2)));
        assert_eq!(
            s.apply(set(1, Field::Collection(String::new()))),
            Ok((1, 2))
        );
        assert!(!s.get(1).unwrap().trashed);
        for bad in [Field::Name(String::new()), Field::Collection(" ".into())] {
            assert_eq!(s.apply(set(1, bad)), Err(Error::Malformed));
        }
        assert_eq!(
            s.apply(set(2, Field::Name("x".into()))),
            Err(Error::NotFound)
        );
        assert_eq!(s.next_id(), 2);
        let mut b = set(1, Field::Trashed(true)).encode();
        *b.last_mut().unwrap() = 2;
        assert_eq!(Record::decode(&b), Err(Error::Malformed));
    }

    #[test]
    fn search_ignores_case_and_sees_name_and_current_text() {
        let mut s = Store::default();
        s.apply(create(1, "Meeting", "Budget CAFFÈ")).unwrap();
        s.apply(revise(1, 1, "minutes", 0)).unwrap();
        let o = s.get(1).unwrap();
        assert!(o.matches("meet") && o.matches("MINUTES") && o.matches(""));
        assert!(!o.matches("caffè"), "only the current revision is searched");
    }

    #[test]
    fn projection_budget_rejects_before_mutation() {
        let mut s=Store::default();
        s.apply(create(1,"large","text")).unwrap();
        s.projected_bytes=MAX_PROJECTED_BYTES-1;
        let before=s.get(1).unwrap().clone();
        let rec=Record{principal:2,change:Change::Properties{id:1,base:1,properties:Properties::new()}};
        assert_eq!(s.check(&rec),Err(Error::Exhausted));
        assert_eq!(s.apply(rec),Err(Error::Exhausted));
        assert_eq!(s.get(1),Some(&before));
        assert_eq!(s.projected_bytes,MAX_PROJECTED_BYTES-1);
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

#[cfg(test)]
mod shared_payload_tests {
    use super::*;
    #[test]
    fn property_revisions_share_text_and_replay_preserves_sharing() {
        let mut store=Store::default();
        let create=Record{principal:2,change:Change::Create{id:1,name:"Note".into(),text:"x".repeat(128*1024)}};
        let (mut bytes,mut head)=crate::journal::frame(&[0;32],&create);
        store.apply(create).unwrap();
        for base in 1..=128 {
            let rec=Record{principal:2,change:Change::Properties{id:1,base,properties:Properties::new()}};
            let (frame,next)=crate::journal::frame(&head,&rec);
            bytes.extend(frame);head=next;
            store.apply(rec).unwrap();
        }
        let replay=crate::journal::replay(&bytes).unwrap();
        assert_eq!(replay.store,store);
        for projection in [&store,&replay.store] {
            let obj=projection.get(1).unwrap();
            assert_eq!(obj.revision(),129);
            assert!(obj.revisions.iter().all(|r|Rc::ptr_eq(&r.text,&obj.at(1).unwrap().text)));
            assert!(projection.projected_bytes<256*1024);
        }
    }
}

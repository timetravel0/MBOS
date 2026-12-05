//! Client/service messages over a channel: `seq` (u32 LE, chosen by the client, echoed in
//! the reply; 0 marks an unsolicited [`Reply::Changed`]) then a tagged body. Identity is
//! never in a message: the service knows it from the channel the message came on.
use alloc::string::String;
use alloc::vec::Vec;

use crate::codec::{Reader, Writer};
use crate::store::Field;
use crate::{Error, MAX_NAME, MAX_TEXT};

/// Most entries in one listing or history reply (the newest are kept).
pub const MAX_ENTRIES: usize = 256;
/// Most bytes of one encoded reply: below the kernel's 64 KiB message limit, which a reply
/// that does not fit would turn into a lost channel.
pub const MAX_REPLY: usize = 60 * 1024;

/// Drops the oldest entries until the listing fits in one reply ([`MAX_ENTRIES`] and
/// [`MAX_REPLY`]).
pub fn fit(v: &mut Vec<Entry>) {
    // seq, tag, count; each entry: id, rev, two length-prefixed strings, trashed.
    let size = |e: &Entry| 8 + 8 + 4 + e.name.len() + 4 + e.collection.len() + 1;
    let (mut n, mut bytes) = (0, 9);
    for e in v.iter().rev() {
        if n == MAX_ENTRIES || bytes + size(e) > MAX_REPLY {
            break;
        }
        n += 1;
        bytes += size(e);
    }
    let skip = v.len() - n;
    v.drain(..skip);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    List,
    /// `rev` 0: the current revision.
    Read {
        id: u64,
        rev: u64,
    },
    History {
        id: u64,
    },
    Create {
        name: String,
        text: String,
    },
    Write {
        id: u64,
        base: u64,
        text: String,
    },
    /// A new revision on `base` repeating the text of revision `rev`.
    Restore {
        id: u64,
        base: u64,
        rev: u64,
    },
    /// A new client channel for the same principal and grants, to hand to a program this
    /// client starts (the editor it opens a document in). Answered by [`Reply::Session`].
    Delegate,
    /// Renames, moves to a collection, trashes or puts back: answered by `Committed` with
    /// the (unchanged) current revision.
    Set {
        id: u64,
        field: Field,
    },
    /// The readable objects whose name or current text contains `query` (any case),
    /// answered by a `Listing`.
    Search {
        query: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub rev: u64,
    pub name: String,
    pub collection: String,
    pub trashed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevInfo {
    pub rev: u64,
    pub principal: u32,
    pub restored_from: u64,
    pub len: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Listing(Vec<Entry>),
    Document {
        id: u64,
        rev: u64,
        latest: u64,
        name: String,
        text: String,
    },
    History {
        id: u64,
        revisions: Vec<RevInfo>,
    },
    Committed {
        id: u64,
        rev: u64,
    },
    Failed(Error),
    /// Another client committed revision `rev` of `id` (sent only to readers of it).
    Changed {
        id: u64,
        rev: u64,
    },
    /// The message carries one handle: the new client channel.
    Session,
}

const ERRORS: [Error; 6] = [
    Error::Malformed,
    Error::Denied,
    Error::Conflict,
    Error::Exhausted,
    Error::NotFound,
    Error::Unavailable,
];

impl Request {
    pub fn encode(&self, seq: u32) -> Vec<u8> {
        let mut w = Writer::default();
        w.u32(seq);
        match self {
            Request::List => w.u8(1),
            Request::Read { id, rev } => w.u8(2).u64(*id).u64(*rev),
            Request::History { id } => w.u8(3).u64(*id),
            Request::Create { name, text } => w.u8(4).str(name).str(text),
            Request::Write { id, base, text } => w.u8(5).u64(*id).u64(*base).str(text),
            Request::Restore { id, base, rev } => w.u8(6).u64(*id).u64(*base).u64(*rev),
            Request::Delegate => w.u8(7),
            Request::Set { id, field } => {
                w.u8(8).u64(*id);
                field.encode(&mut w);
                &mut w
            }
            Request::Search { query } => w.u8(9).str(query),
        };
        w.0
    }

    pub fn decode(b: &[u8]) -> Result<(u32, Request), Error> {
        let mut r = Reader(b);
        let seq = r.u32()?;
        let req = match r.u8()? {
            1 => Request::List,
            2 => Request::Read {
                id: r.u64()?,
                rev: r.u64()?,
            },
            3 => Request::History { id: r.u64()? },
            4 => Request::Create {
                name: r.str(MAX_NAME)?,
                text: r.str(MAX_TEXT)?,
            },
            5 => Request::Write {
                id: r.u64()?,
                base: r.u64()?,
                text: r.str(MAX_TEXT)?,
            },
            6 => Request::Restore {
                id: r.u64()?,
                base: r.u64()?,
                rev: r.u64()?,
            },
            7 => Request::Delegate,
            8 => Request::Set {
                id: r.u64()?,
                field: Field::decode(&mut r)?,
            },
            9 => Request::Search {
                query: r.str(MAX_NAME)?,
            },
            _ => return Err(Error::Malformed),
        };
        r.end()?;
        if seq == 0 {
            return Err(Error::Malformed);
        }
        Ok((seq, req))
    }
}

impl Reply {
    pub fn encode(&self, seq: u32) -> Vec<u8> {
        let mut w = Writer::default();
        w.u32(seq);
        match self {
            Reply::Listing(v) => {
                w.u8(1).u32(v.len() as u32);
                for e in v {
                    w.u64(e.id)
                        .u64(e.rev)
                        .str(&e.name)
                        .str(&e.collection)
                        .u8(e.trashed as u8);
                }
            }
            Reply::Document {
                id,
                rev,
                latest,
                name,
                text,
            } => {
                w.u8(2).u64(*id).u64(*rev).u64(*latest).str(name).str(text);
            }
            Reply::History { id, revisions } => {
                w.u8(3).u64(*id).u32(revisions.len() as u32);
                for h in revisions {
                    w.u64(h.rev)
                        .u32(h.principal)
                        .u64(h.restored_from)
                        .u32(h.len);
                }
            }
            Reply::Committed { id, rev } => {
                w.u8(4).u64(*id).u64(*rev);
            }
            Reply::Failed(e) => {
                w.u8(5)
                    .u8(ERRORS.iter().position(|x| x == e).unwrap_or(0) as u8);
            }
            Reply::Changed { id, rev } => {
                w.u8(6).u64(*id).u64(*rev);
            }
            Reply::Session => {
                w.u8(7);
            }
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Result<(u32, Reply), Error> {
        let mut r = Reader(b);
        let seq = r.u32()?;
        let count = |r: &mut Reader| -> Result<usize, Error> {
            let n = r.u32()? as usize;
            if n > MAX_ENTRIES {
                Err(Error::Malformed)
            } else {
                Ok(n)
            }
        };
        let reply = match r.u8()? {
            1 => {
                let n = count(&mut r)?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(Entry {
                        id: r.u64()?,
                        rev: r.u64()?,
                        name: r.str(MAX_NAME)?,
                        collection: r.str(MAX_NAME)?,
                        trashed: match r.u8()? {
                            0 => false,
                            1 => true,
                            _ => return Err(Error::Malformed),
                        },
                    });
                }
                Reply::Listing(v)
            }
            2 => Reply::Document {
                id: r.u64()?,
                rev: r.u64()?,
                latest: r.u64()?,
                name: r.str(MAX_NAME)?,
                text: r.str(MAX_TEXT)?,
            },
            3 => {
                let id = r.u64()?;
                let n = count(&mut r)?;
                let mut revisions = Vec::with_capacity(n);
                for _ in 0..n {
                    revisions.push(RevInfo {
                        rev: r.u64()?,
                        principal: r.u32()?,
                        restored_from: r.u64()?,
                        len: r.u32()?,
                    });
                }
                Reply::History { id, revisions }
            }
            4 => Reply::Committed {
                id: r.u64()?,
                rev: r.u64()?,
            },
            5 => Reply::Failed(*ERRORS.get(r.u8()? as usize).ok_or(Error::Malformed)?),
            6 => Reply::Changed {
                id: r.u64()?,
                rev: r.u64()?,
            },
            7 => Reply::Session,
            _ => return Err(Error::Malformed),
        };
        r.end()?;
        Ok((seq, reply))
    }
}

/// Launcher → service, on the control channel only init hands out. A `Bind` message carries
/// one handle: the service end of a new client channel, which the service binds to
/// `principal` (the launcher's assertion of who the app acts for).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Bind {
        principal: u32,
        write: bool,
    },
    /// Ends the principal's access: its sessions fail on their next request.
    Revoke {
        principal: u32,
    },
}

impl Control {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        match self {
            Control::Bind { principal, write } => w.u8(1).u32(*principal).u8(*write as u8),
            Control::Revoke { principal } => w.u8(2).u32(*principal),
        };
        w.0
    }

    pub fn decode(b: &[u8]) -> Result<Control, Error> {
        let mut r = Reader(b);
        let c = match r.u8()? {
            1 => {
                let principal = r.u32()?;
                let write = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::Malformed),
                };
                Control::Bind { principal, write }
            }
            2 => Control::Revoke {
                principal: r.u32()?,
            },
            _ => return Err(Error::Malformed),
        };
        r.end()?;
        match c {
            // 0 is nobody; SYSTEM is reserved for what the system ships.
            Control::Bind {
                principal: 0 | crate::SYSTEM,
                ..
            }
            | Control::Revoke { principal: 0 } => Err(Error::Malformed),
            c => Ok(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_messages() {
        for c in [
            Control::Bind {
                principal: 1000,
                write: true,
            },
            Control::Bind {
                principal: 7,
                write: false,
            },
            Control::Revoke { principal: 7 },
        ] {
            assert_eq!(Control::decode(&c.encode()), Ok(c));
        }
        for bad in [
            &[1u8, 0, 0, 0, 0, 1][..],
            &[1, 1, 0, 0, 0, 2],
            &[2, 0, 0, 0, 0],
            &[2, 1, 0, 0, 0, 0],
            &[1, 1, 0, 0, 0, 1],
            &[3],
            &[],
        ] {
            assert_eq!(Control::decode(bad), Err(Error::Malformed), "{bad:?}");
        }
    }

    #[test]
    fn requests_round_trip_and_reject_garbage() {
        let all = [
            Request::List,
            Request::Read { id: 3, rev: 0 },
            Request::History { id: 3 },
            Request::Create {
                name: "Note".into(),
                text: "Caffè ✓".into(),
            },
            Request::Write {
                id: 3,
                base: 2,
                text: "".into(),
            },
            Request::Restore {
                id: 3,
                base: 4,
                rev: 1,
            },
            Request::Delegate,
            Request::Set {
                id: 3,
                field: Field::Name("Renamed".into()),
            },
            Request::Set {
                id: 3,
                field: Field::Collection(String::new()),
            },
            Request::Set {
                id: 3,
                field: Field::Trashed(true),
            },
            Request::Search {
                query: "caffè".into(),
            },
        ];
        for q in all {
            let b = q.encode(7);
            assert_eq!(Request::decode(&b), Ok((7, q.clone())));
            for cut in 0..b.len() {
                assert_eq!(Request::decode(&b[..cut]), Err(Error::Malformed));
            }
            let mut extra = b.clone();
            extra.push(0);
            assert_eq!(Request::decode(&extra), Err(Error::Malformed));
            assert_eq!(Request::decode(&q.encode(0)), Err(Error::Malformed));
        }
        let mut bad = Request::Create {
            name: "n".into(),
            text: "t".into(),
        }
        .encode(1);
        let at = bad.len() - 1;
        bad[at] = 0xff;
        assert_eq!(Request::decode(&bad), Err(Error::Malformed));
        let huge = Request::Write {
            id: 1,
            base: 0,
            text: "x".repeat(MAX_TEXT + 1),
        }
        .encode(1);
        assert_eq!(Request::decode(&huge), Err(Error::Malformed));
        assert_eq!(Request::decode(&[1, 0, 0, 0, 99]), Err(Error::Malformed));
        let long = Request::Search {
            query: "q".repeat(MAX_NAME + 1),
        }
        .encode(1);
        assert_eq!(Request::decode(&long), Err(Error::Malformed));
    }

    #[test]
    fn a_fitted_listing_always_fits_in_one_message() {
        let long = |c: char| core::iter::repeat_n(c, MAX_NAME).collect::<String>();
        let mut v: Vec<Entry> = (1..=MAX_ENTRIES as u64 + 10)
            .map(|id| Entry {
                id,
                rev: u64::MAX,
                name: long('n'),
                collection: long('c'),
                trashed: true,
            })
            .collect();
        fit(&mut v);
        let bytes = Reply::Listing(v.clone()).encode(u32::MAX).len();
        assert!(bytes <= MAX_REPLY && bytes > MAX_REPLY - 300, "{bytes}");
        assert_eq!(
            v.last().map(|e| e.id),
            Some(MAX_ENTRIES as u64 + 10),
            "newest kept"
        );
        let mut small: Vec<Entry> = v.iter().take(3).cloned().collect();
        fit(&mut small);
        assert_eq!(small.len(), 3);
    }

    #[test]
    fn replies_round_trip() {
        let all = [
            Reply::Listing(alloc::vec![Entry {
                id: 1,
                rev: 2,
                name: "a".into(),
                collection: "Work".into(),
                trashed: true,
            }]),
            Reply::Document {
                id: 1,
                rev: 1,
                latest: 2,
                name: "a".into(),
                text: "t".into(),
            },
            Reply::History {
                id: 1,
                revisions: alloc::vec![RevInfo {
                    rev: 1,
                    principal: 5,
                    restored_from: 0,
                    len: 9
                }],
            },
            Reply::Committed { id: 1, rev: 3 },
            Reply::Failed(Error::Conflict),
            Reply::Failed(Error::Unavailable),
            Reply::Changed { id: 1, rev: 4 },
            Reply::Session,
        ];
        for p in all {
            assert_eq!(Reply::decode(&p.encode(9)), Ok((9, p.clone())));
        }
    }
}

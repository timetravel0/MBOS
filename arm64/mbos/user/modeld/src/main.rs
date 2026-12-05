//! modeld: the MBOS authoritative model service (ARM64 profile).
//!
//! init starts it once with two startup handles: a resource reduced to `MODEL_STORE` (used
//! once to open the journal, then closed) and the service end of the control channel. It
//! is the only process that can open the journal; every app reaches documents through a
//! client channel the launcher bound to a principal ([`Control::Bind`]). Requests are
//! handled one at a time, so validation and durable append are serialized: a commit is
//! acknowledged only after the journal append is synced, and the in-memory store is
//! changed only after that.
//!
//! The journal is replayed at start (`mbos_model::journal::replay`). A torn last append is
//! truncated and reported; any other damage makes the service refuse every request
//! (`Unavailable`) rather than serve or repair a silently altered history.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use mbos_model::capability::{Grant, Operation};
use mbos_model::journal::{self, Digest};
use mbos_model::proto::{Control, Entry, MAX_ENTRIES, Reply, Request, RevInfo};
use mbos_model::store::{Change, Record, Store};
use mbos_model::{Edit, Error, Session, authorized, next_revision, resource};
use vibe_rt::abi::{obj, rights, signals};
use vibe_rt::channel::Channel;
use vibe_rt::fs::File;
use vibe_rt::handle::{wait_item, wait_many};
use vibe_rt::process::take_startup_handle_of_type;
use vibe_rt::{Handle, println};

vibe_rt::entry!(main);

/// Most client channels served at once; a bind beyond is closed at once.
const MAX_CLIENTS: usize = 64;

struct Grants {
    read: bool,
    write: bool,
    generation: u64,
}

struct Conn {
    ch: Channel,
    session: Session,
}

struct Service {
    file: File,
    store: Store,
    head: Digest,
    end: u64,
    /// The journal could not be verified or written back to a known state.
    failed: bool,
    grants: BTreeMap<u32, Grants>,
}

impl Service {
    fn open(file: File) -> Service {
        let mut s = Service {
            file,
            store: Store::default(),
            head: [0; 32],
            end: 0,
            failed: true,
            grants: BTreeMap::new(),
        };
        let mut bytes = Vec::new();
        if let Err(e) = s.file.read_to_end(&mut bytes) {
            println!(
                "modeld: cannot read the journal ({:?}); refusing requests",
                e
            );
            return s;
        }
        match journal::replay(&bytes) {
            Ok(r) => {
                if r.torn > 0 {
                    if s.file
                        .set_len(r.valid)
                        .and_then(|()| s.file.sync_all())
                        .is_err()
                    {
                        println!("modeld: cannot drop a torn append; refusing requests");
                        return s;
                    }
                    println!(
                        "modeld: recovered: dropped {} bytes of an interrupted append",
                        r.torn
                    );
                }
                println!(
                    "modeld: ready, {} records, {} objects, head {}",
                    r.records,
                    r.store.objects.len(),
                    hex8(&r.head)
                );
                (s.store, s.head, s.end, s.failed) = (r.store, r.head, r.valid, false);
            }
            Err(c) => println!(
                "modeld: journal damaged at byte {} ({:?}); refusing requests",
                c.offset, c.error
            ),
        }
        s
    }

    fn may(&self, session: Session, id: u64, op: Operation) -> bool {
        let Some(g) = self.grants.get(&session.principal) else {
            return false;
        };
        let granted = match op {
            Operation::Read => g.read,
            Operation::Write => g.write,
            Operation::Propose => false,
        };
        let name = resource(id);
        let name = core::str::from_utf8(&name).unwrap_or("");
        granted
            && authorized(
                id,
                op,
                session,
                Grant {
                    principal: session.principal,
                    resource: name,
                    operation: op,
                    generation: g.generation,
                },
                g.generation,
            )
    }

    /// The grant `next_revision` checks writes against (empty when not granted).
    fn write_check(&self, session: Session, edit: Edit<'_>, current: u64) -> Result<u64, Error> {
        if !self.may(session, edit.id, Operation::Write) {
            return Err(Error::Denied);
        }
        let g = &self.grants[&session.principal];
        let name = resource(edit.id);
        let name = core::str::from_utf8(&name).unwrap_or("");
        let grant = Grant {
            principal: session.principal,
            resource: name,
            operation: Operation::Write,
            generation: g.generation,
        };
        next_revision(edit, edit.id, current, session, grant, g.generation)
    }

    fn commit(&mut self, rec: Record) -> Result<(u64, u64), Error> {
        self.store.check(&rec)?;
        let (bytes, head) = journal::frame(&self.head, &rec);
        let written = self
            .file
            .write_all_at(&bytes, self.end)
            .and_then(|()| self.file.sync_all());
        if written.is_err() {
            // Back to the last acknowledged state, or stop accepting anything.
            if self
                .file
                .set_len(self.end)
                .and_then(|()| self.file.sync_all())
                .is_err()
            {
                self.failed = true;
            }
            println!("modeld: append failed; nothing committed");
            return Err(Error::Unavailable);
        }
        self.end += bytes.len() as u64;
        self.head = head;
        self.store.apply(rec)
    }

    fn handle(&mut self, s: Session, req: Request) -> Result<Reply, Error> {
        if self.failed {
            return Err(Error::Unavailable);
        }
        match req {
            // Answered by the loop, which owns the channels.
            Request::Delegate => Err(Error::Malformed),
            Request::List => {
                let mut v: Vec<Entry> = self
                    .store
                    .objects
                    .iter()
                    .filter(|(id, _)| self.may(s, **id, Operation::Read))
                    .map(|(id, o)| Entry {
                        id: *id,
                        rev: o.revision(),
                        name: o.name.clone(),
                    })
                    .collect();
                let skip = v.len().saturating_sub(MAX_ENTRIES);
                v.drain(..skip);
                Ok(Reply::Listing(v))
            }
            Request::Read { id, rev } => {
                if !self.may(s, id, Operation::Read) {
                    return Err(Error::Denied);
                }
                let o = self.store.get(id).ok_or(Error::NotFound)?;
                let rev = if rev == 0 { o.revision() } else { rev };
                let r = o.at(rev).ok_or(Error::NotFound)?;
                Ok(Reply::Document {
                    id,
                    rev,
                    latest: o.revision(),
                    name: o.name.clone(),
                    text: r.text.clone(),
                })
            }
            Request::History { id } => {
                if !self.may(s, id, Operation::Read) {
                    return Err(Error::Denied);
                }
                let o = self.store.get(id).ok_or(Error::NotFound)?;
                let skip = o.revisions.len().saturating_sub(MAX_ENTRIES);
                let revisions = (skip..o.revisions.len())
                    .map(|i| {
                        let r = &o.revisions[i];
                        RevInfo {
                            rev: i as u64 + 1,
                            principal: r.principal,
                            restored_from: r.restored_from,
                            len: r.text.len() as u32,
                        }
                    })
                    .collect();
                Ok(Reply::History { id, revisions })
            }
            Request::Create { name, text } => {
                let id = self.store.next_id();
                self.write_check(
                    s,
                    Edit {
                        id,
                        expected: 0,
                        text: &text,
                    },
                    0,
                )?;
                let (id, rev) = self.commit(Record {
                    principal: s.principal,
                    change: Change::Create { id, name, text },
                })?;
                Ok(Reply::Committed { id, rev })
            }
            Request::Write { id, base, text } => {
                let current = self.current(s, id)?;
                self.write_check(
                    s,
                    Edit {
                        id,
                        expected: base,
                        text: &text,
                    },
                    current,
                )?;
                let (id, rev) = self.commit(Record {
                    principal: s.principal,
                    change: Change::Revise {
                        id,
                        base,
                        text,
                        restored_from: 0,
                    },
                })?;
                Ok(Reply::Committed { id, rev })
            }
            Request::Restore { id, base, rev } => {
                let current = self.current(s, id)?;
                let text = self
                    .store
                    .get(id)
                    .and_then(|o| o.at(rev))
                    .ok_or(Error::NotFound)?
                    .text
                    .clone();
                self.write_check(
                    s,
                    Edit {
                        id,
                        expected: base,
                        text: &text,
                    },
                    current,
                )?;
                let change = Change::Revise {
                    id,
                    base,
                    text,
                    restored_from: rev,
                };
                let (id, rev) = self.commit(Record {
                    principal: s.principal,
                    change,
                })?;
                Ok(Reply::Committed { id, rev })
            }
        }
    }

    /// The current revision of `id`, after checking `s` may write it (so a refusal does not
    /// reveal whether the object exists).
    fn current(&self, s: Session, id: u64) -> Result<u64, Error> {
        if !self.may(s, id, Operation::Write) {
            return Err(Error::Denied);
        }
        self.store
            .get(id)
            .map(|o| o.revision())
            .ok_or(Error::NotFound)
    }

    fn control(&mut self, c: Control, handles: &mut Vec<Handle>, conns: &mut Vec<Conn>) {
        match c {
            Control::Bind { principal, write } => {
                let Some(h) = handles.pop() else { return };
                let is_channel = h
                    .info()
                    .is_ok_and(|i| i.obj_type == obj::CHANNEL && i.rights & rights::READ != 0);
                if !is_channel || conns.len() >= MAX_CLIENTS {
                    println!("modeld: bind for principal {} refused", principal);
                    return;
                }
                let g = self.grants.entry(principal).or_insert(Grants {
                    read: false,
                    write: false,
                    generation: 1,
                });
                (g.read, g.write) = (true, write);
                conns.push(Conn {
                    ch: Channel::from_handle(h),
                    session: Session {
                        principal,
                        generation: g.generation,
                    },
                });
            }
            Control::Revoke { principal } => {
                if let Some(g) = self.grants.get_mut(&principal) {
                    (g.read, g.write) = (false, false);
                    g.generation += 1;
                }
                println!("modeld: principal {} revoked", principal);
            }
        }
    }
}

/// A new channel bound to the same principal and grant generation as `s`.
fn delegate(svc: &Service, s: Session, conns: &mut Vec<Conn>) -> Result<Handle, Error> {
    let live = svc
        .grants
        .get(&s.principal)
        .is_some_and(|g| g.read && g.generation == s.generation);
    if !live {
        return Err(Error::Denied);
    }
    if conns.len() >= MAX_CLIENTS {
        return Err(Error::Exhausted);
    }
    let (client, server) = Channel::create().map_err(|_| Error::Exhausted)?;
    let h = client
        .into_handle()
        .duplicate(mbos_client::CLIENT_RIGHTS)
        .map_err(|_| Error::Exhausted)?;
    conns.push(Conn {
        ch: server,
        session: s,
    });
    Ok(h)
}

fn hex8(d: &Digest) -> alloc::string::String {
    d[..4].iter().map(|b| alloc::format!("{:02x}", b)).collect()
}

fn main() {
    let store = take_startup_handle_of_type(obj::RESOURCE);
    let control = take_startup_handle_of_type(obj::CHANNEL).map(Channel::from_handle);
    let (Some(store), Some(control)) = (store, control) else {
        println!("modeld: started without the model store and control channel; exiting");
        return;
    };
    let file = match File::model_store(&store) {
        Ok(f) => f,
        Err(e) => {
            println!("modeld: cannot open the model store ({:?}); exiting", e);
            return;
        }
    };
    drop(store);
    let mut svc = Service::open(file);
    let mut conns: Vec<Conn> = Vec::new();
    let mut items = Vec::new();
    loop {
        items.clear();
        items.push(wait_item(&control, signals::READABLE));
        for c in &conns {
            items.push(wait_item(&c.ch, signals::READABLE | signals::PEER_CLOSED));
        }
        if wait_many(&mut items, None).is_err() {
            continue;
        }
        let mut buf = Vec::new();
        let mut hs = Vec::new();
        if items[0].observed & signals::READABLE != 0 && control.read(&mut buf, &mut hs).is_ok() {
            match Control::decode(&buf) {
                Ok(c) => svc.control(c, &mut hs, &mut conns),
                Err(_) => println!("modeld: malformed control message"),
            }
        }
        let mut closed = Vec::new();
        for (i, it) in items[1..].iter().enumerate() {
            if it.observed & signals::READABLE != 0 {
                let (mut buf, mut hs) = (Vec::new(), Vec::new());
                if conns[i].ch.read(&mut buf, &mut hs).is_err() {
                    closed.push(i);
                    continue;
                }
                let session = conns[i].session;
                if let Ok((seq, Request::Delegate)) = Request::decode(&buf)
                    && hs.is_empty()
                {
                    let reply = delegate(&svc, session, &mut conns);
                    let (bytes, mut out) = match reply {
                        Ok(h) => (Reply::Session.encode(seq), alloc::vec![h]),
                        Err(e) => (Reply::Failed(e).encode(seq), Vec::new()),
                    };
                    if conns[i].ch.write(&bytes, &mut out).is_err() {
                        closed.push(i);
                    }
                    continue;
                }
                let (seq, reply, changed) = match Request::decode(&buf) {
                    // A client never sends handles; any it does are closed with `hs`.
                    Ok((seq, req)) if hs.is_empty() => match svc.handle(session, req) {
                        Ok(r @ Reply::Committed { id, rev }) => (seq, r, Some((id, rev))),
                        Ok(r) => (seq, r, None),
                        Err(e) => (seq, Reply::Failed(e), None),
                    },
                    Ok((seq, _)) => (seq, Reply::Failed(Error::Malformed), None),
                    Err(_) => (0, Reply::Failed(Error::Malformed), None),
                };
                if conns[i]
                    .ch
                    .write(&reply.encode(seq), &mut Vec::new())
                    .is_err()
                {
                    closed.push(i);
                }
                if let Some((id, rev)) = changed {
                    let notice = Reply::Changed { id, rev }.encode(0);
                    for (j, c) in conns.iter().enumerate() {
                        if j != i && svc.may(c.session, id, Operation::Read) {
                            let _ = c.ch.write(&notice, &mut Vec::new());
                        }
                    }
                }
            } else if it.observed & signals::PEER_CLOSED != 0 {
                closed.push(i);
            }
        }
        for i in closed.into_iter().rev() {
            conns.remove(i);
        }
    }
}

#![no_std]
//! Talking to the MBOS model service (`/bin/modeld`) over vibeOS channels.
//!
//! Nothing here names or discovers the service: the only ways to reach it are handles that
//! init created. A launcher holds the **control** channel (exactly [`CONTROL_RIGHTS`]: init
//! gives it to the session and to a `run=` program, nothing else) and binds a new **client**
//! channel to a principal for each app it starts ([`Control::bind`]); the app receives the
//! client end as a startup handle with exactly [`CLIENT_RIGHTS`] ([`Client::from_startup`]).
//! The service knows who is calling from the channel a message arrives on, never from the
//! message.
extern crate alloc;

use alloc::vec::Vec;

use mbos_model::proto::{Control as Ctl, Reply, Request};
use vibe_rt::abi::{obj, rights};
use vibe_rt::channel::Channel;
use vibe_rt::process::{
    startup_handle_count, startup_handle_rights, startup_handle_type, take_startup_handle,
};
use vibe_rt::time::{Duration, Instant};
use vibe_rt::{AsHandle, Error, Handle, Result};

pub use mbos_model as model;

/// The launcher's end of the control channel.
pub const CONTROL_RIGHTS: u32 = rights::BASIC | rights::READ | rights::WRITE;
/// An app's end of its client channel: it can be moved (into the app) but not copied.
pub const CLIENT_RIGHTS: u32 = rights::TRANSFER | rights::READ | rights::WRITE | rights::WAIT;
/// How long a request may wait for the service.
pub const TIMEOUT: Duration = Duration::from_secs(10);

fn take_channel(want: u32) -> Option<Handle> {
    let i = (0..startup_handle_count().min(32)).find(|&i| {
        startup_handle_type(i) == Some(obj::CHANNEL) && startup_handle_rights(i) == Some(want)
    })?;
    take_startup_handle(i)
}

pub struct Control(Channel);

impl Control {
    pub fn from_startup() -> Option<Control> {
        take_channel(CONTROL_RIGHTS).map(|h| Control(Channel::from_handle(h)))
    }

    /// A new client channel bound to `principal` (read, plus write if `write`); returns the
    /// end to hand to the app.
    pub fn bind(&self, principal: u32, write: bool) -> Result<Handle> {
        let (client, server) = Channel::create()?;
        let msg = Ctl::Bind { principal, write }.encode();
        self.0.write(&msg, &mut alloc::vec![server.into_handle()])?;
        client.into_handle().duplicate(CLIENT_RIGHTS)
    }

    pub fn revoke(&self, principal: u32) -> Result<()> {
        self.0
            .write(&Ctl::Revoke { principal }.encode(), &mut Vec::new())
    }
}

/// A failed request: the transport, or the service's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Transport(Error),
    Service(model::Error),
    /// The service answered something that does not fit the request.
    Protocol,
}

pub struct Client {
    ch: Channel,
    seq: u32,
    /// `Changed { id, rev }` notices received and not yet taken ([`Client::take_changes`]).
    changes: Vec<(u64, u64)>,
}

impl Client {
    pub fn from_startup() -> Option<Client> {
        take_channel(CLIENT_RIGHTS).map(Client::from_handle)
    }

    pub fn from_handle(h: Handle) -> Client {
        Client {
            ch: Channel::from_handle(h),
            seq: 0,
            changes: Vec::new(),
        }
    }

    /// For wait sets: readable when a notice (or a late reply) is queued.
    pub fn handle(&self) -> &Handle {
        self.ch.as_handle()
    }

    /// Sends `req` and waits for its reply, keeping notices that arrive meanwhile.
    pub fn call(&mut self, req: &Request) -> core::result::Result<Reply, Failure> {
        self.exchange(req).map(|(r, _)| r)
    }

    /// A new client channel for this principal (to start a program with).
    pub fn delegate(&mut self) -> core::result::Result<Handle, Failure> {
        match self.exchange(&Request::Delegate)? {
            (Reply::Session, mut hs) if hs.len() == 1 => Ok(hs.pop().unwrap()),
            _ => Err(Failure::Protocol),
        }
    }

    fn exchange(&mut self, req: &Request) -> core::result::Result<(Reply, Vec<Handle>), Failure> {
        self.seq = self.seq.wrapping_add(1).max(1);
        let seq = self.seq;
        self.ch
            .write(&req.encode(seq), &mut Vec::new())
            .map_err(Failure::Transport)?;
        let deadline = Some(Instant::now() + TIMEOUT);
        loop {
            let mut buf = Vec::new();
            let mut hs = Vec::new();
            self.ch
                .recv(&mut buf, &mut hs, deadline)
                .map_err(Failure::Transport)?;
            match Reply::decode(&buf) {
                Ok((0, Reply::Changed { id, rev })) => self.changes.push((id, rev)),
                Ok((s, Reply::Failed(e))) if s == seq => return Err(Failure::Service(e)),
                Ok((s, r)) if s == seq => return Ok((r, hs)),
                Ok(_) => {} // a reply to an earlier request that timed out
                Err(_) => return Err(Failure::Protocol),
            }
        }
    }

    /// Notices queued now (never blocks).
    pub fn take_changes(&mut self) -> Vec<(u64, u64)> {
        loop {
            let mut buf = Vec::new();
            let mut hs = Vec::new();
            match self.ch.read(&mut buf, &mut hs) {
                Ok(()) => {
                    if let Ok((0, Reply::Changed { id, rev })) = Reply::decode(&buf) {
                        self.changes.push((id, rev));
                    }
                }
                Err(_) => break,
            }
        }
        core::mem::take(&mut self.changes)
    }
}

/// The principal the desktop launcher binds `model` apps to (one local user for now).
pub const DESKTOP_USER: u32 = 1000;

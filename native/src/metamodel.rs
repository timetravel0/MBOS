//! Bounded schema for the first native model graph; no duplicate value store.
use crate::journal::{self, State};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Amount,
    Projection,
}
#[derive(Clone, Copy)]
pub enum Reference {
    Live(u64),
    Pinned(u64, u64),
}
#[derive(Clone, Copy)]
pub struct Object {
    pub id: u64,
    pub name: &'static str,
    pub kind: Kind,
    pub authority: u32,
    pub reference: Option<Reference>,
}
pub const OBJECTS: [Object; 3] = [
    Object {
        id: 1,
        name: "budget",
        kind: Kind::Amount,
        authority: 1,
        reference: None,
    },
    Object {
        id: 2,
        name: "report",
        kind: Kind::Projection,
        authority: 1,
        reference: Some(Reference::Live(1)),
    },
    Object {
        id: 3,
        name: "contract",
        kind: Kind::Projection,
        authority: 1,
        reference: Some(Reference::Pinned(1, 1)),
    },
];
pub fn object(id: u64) -> Option<Object> {
    OBJECTS.iter().find(|o| o.id == id).copied()
}
pub fn resolve(state: State, id: u64) -> Result<u64, ()> {
    let o = object(id).ok_or(())?;
    match (o.kind, o.reference) {
        (Kind::Amount, None) => Ok(state.value),
        (Kind::Projection, Some(Reference::Live(target)))
            if object(target).is_some_and(|t| t.kind == Kind::Amount) =>
        {
            Ok(state.value)
        }
        (Kind::Projection, Some(Reference::Pinned(target, rev)))
            if object(target).is_some_and(|t| t.kind == Kind::Amount) =>
        {
            journal::historical(state, rev)
        }
        _ => Err(()),
    }
}
pub fn writable(id: u64, actor: u32, value: u64) -> bool {
    object(id)
        .is_some_and(|o| o.kind == Kind::Amount && o.authority == actor && value <= 999_999_999)
}
pub fn impact(id: u64) -> u64 {
    OBJECTS
        .iter()
        .filter(|o| matches!(o.reference,Some(Reference::Live(target)) if target==id))
        .fold(0, |mask, o| mask | (1 << o.id))
}
pub fn verify(state: State) -> Result<(), ()> {
    if resolve(state, 1)? != state.value
        || resolve(state, 2)? != state.value
        || resolve(state, 3)? != state.initial
        || impact(1) != 4
        || resolve(state, 99).is_ok()
        || writable(2, 1, 10)
        || writable(1, 2, 10)
        || writable(1, 1, 1_000_000_000)
    {
        return Err(());
    }
    crate::line(format_args!("MBOS METAMODEL LIVE PINNED IMPACT PASS"));
    Ok(())
}

pub fn scalar_valid(kind: u64, value: u64) -> bool {
    match kind {
        1 => value <= 100,
        2 => value <= 1,
        3 => value <= 999_999_999,
        _ => false,
    }
}

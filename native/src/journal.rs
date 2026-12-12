//! Fixed append-only budget journal. CRC is accidental-corruption detection,
//! not authentication. Malformed nonempty records fail closed.
use crate::disk;
const MAGIC: &[u8; 8] = b"MBOSN001";
const MAX: u64 = 64;
#[derive(Clone, Copy)]
pub struct State {
    pub revision: u64,
    pub value: u64,
    pub initial: u64,
}
fn crc(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for &x in b {
        c ^= u32::from(x);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(c & 1));
        }
    }
    !c
}
fn num(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}
fn encode(s: State, actor: u64, id: u64, kind: u64, previous: u64) -> [u8; 512] {
    let mut b = [0u8; 512];
    b[..8].copy_from_slice(MAGIC);
    for (i, n) in [
        (8, s.revision),
        (16, s.value),
        (24, s.initial),
        (32, actor),
        (40, id),
        (48, kind),
        (56, previous),
    ] {
        b[i..i + 8].copy_from_slice(&n.to_le_bytes());
    }
    let c = crc(&b[..508]);
    b[508..].copy_from_slice(&c.to_le_bytes());
    b
}
#[inline(never)]
fn validate(b: &[u8; 512], revision: u64, initial: u64) -> Result<(), ()> {
    if &b[..8] != MAGIC
        || num(b, 8) != revision
        || num(b, 24) != initial
        || crc(&b[..508]) != u32::from_le_bytes(b[508..].try_into().unwrap())
        || b[64..508].iter().any(|&x| x != 0)
    {
        return Err(());
    }
    Ok(())
}
fn decode(b: &[u8; 512], revision: u64, initial: u64) -> Result<State, ()> {
    validate(b, revision, initial)?;
    let value = num(b, 16);
    if num(b, 40) != 0 {
        return Err(());
    }
    if num(b, 48) != 0 || num(b, 56) != 0 {
        return Err(());
    }
    if revision == 1 {
        if initial != 50000 || value != initial || num(b, 32) != 0 {
            return Err(());
        }
    } else if num(b, 32) != 1 || !crate::metamodel::writable(1, 1, value) {
        return Err(());
    }
    Ok(State {
        revision,
        value,
        initial,
    })
}
fn persist(slot: u32, b: [u8; 512]) -> Result<(), ()> {
    if disk::read(slot)?.iter().any(|&x| x != 0) {
        return Err(());
    }
    disk::write(slot, &b)?;
    if disk::read(slot)? != b {
        return Err(());
    }
    Ok(())
}
pub fn recover() -> Result<State, ()> {
    let mut state = State {
        revision: 0,
        value: 0,
        initial: 0,
    };
    let mut gap = false;
    for i in 0..MAX {
        let b = disk::read(i as u32)?;
        if b.iter().all(|&x| x == 0) {
            gap = true;
            continue;
        }
        if gap {
            return Err(());
        }
        if num(&b, 40) == 0 {
            state = decode(
                &b,
                state.revision + 1,
                if state.revision == 0 {
                    50000
                } else {
                    state.initial
                },
            )?;
        } else {
            let (id, kind, previous, value) = extra(&b, state)?;
            check_extra(state, id, kind, previous, value)?;
            state.revision += 1;
        }
    }
    if state.revision == 0 {
        state = State {
            revision: 1,
            value: 50000,
            initial: 50000,
        };
        persist(0, encode(state, 0, 0, 0, 0))?;
    }
    Ok(state)
}
pub fn append(s: State, expected: u64, value: u64, actor: u64) -> Result<State, ()> {
    if expected != s.revision
        || s.revision >= MAX
        || actor != 1
        || !crate::metamodel::writable(1, actor as u32, value)
    {
        return Err(());
    }
    let next = State {
        revision: s.revision + 1,
        value,
        initial: s.initial,
    };
    persist(s.revision as u32, encode(next, actor, 0, 0, 0))?;
    Ok(next)
}

pub fn historical(state: State, revision: u64) -> Result<u64, ()> {
    if revision == 0 || revision > state.revision {
        return Err(());
    }
    let b = disk::read((revision - 1) as u32)?;
    Ok(decode(&b, revision, state.initial)?.value)
}

// Additional scalar objects share the same global append-only journal.
// Their revision is the global sequence number of their latest event.
fn extra(b: &[u8; 512], s: State) -> Result<(u64, u64, u64, u64), ()> {
    if s.revision == 0 || num(b, 32) != 1 {
        return Err(());
    }
    validate(b, s.revision + 1, s.initial)?;
    Ok((num(b, 40), num(b, 48), num(b, 56), num(b, 16)))
}
pub fn get_extra(s: State, id: u64) -> Result<Option<(u64, u64, u64)>, ()> {
    if !(4..64).contains(&id) {
        return Err(());
    }
    for slot in (0..s.revision).rev() {
        let b = disk::read(slot as u32)?;
        if num(&b, 40) == id {
            let prior = State {
                revision: slot,
                ..s
            };
            let (_, kind, _, value) = extra(&b, prior)?;
            return Ok(Some((slot + 1, kind, value)));
        }
    }
    Ok(None)
}
fn check_extra(s: State, id: u64, kind: u64, previous: u64, value: u64) -> Result<(), ()> {
    if !crate::metamodel::scalar_valid(kind, value) {
        return Err(());
    }
    match get_extra(s, id)? {
        None if previous == 0 => Ok(()),
        Some((rev, k, _)) if rev == previous && k == kind => Ok(()),
        _ => Err(()),
    }
}
pub fn put_extra(
    s: State,
    id: u64,
    kind: u64,
    previous: u64,
    value: u64,
    actor: u64,
) -> Result<State, ()> {
    if actor != 1 || s.revision == 0 || s.revision >= MAX {
        return Err(());
    }
    check_extra(s, id, kind, previous, value)?;
    let next = State {
        revision: s.revision + 1,
        ..s
    };
    persist(
        s.revision as u32,
        encode(State { value, ..next }, actor, id, kind, previous),
    )?;
    Ok(next)
}

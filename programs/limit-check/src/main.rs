//! limit-check: a program from outside MBOS, written against docs/PROGRAMS.md only.
//!
//! In each document it was given it looks for a field `X` beside `X_min` or `X_max`, compares
//! them, and proposes the field `X_check` with what it found, if that is not already there.
//! It changes nothing: a person reads the proposal in Approvals.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use alloc::string::String;

use limit_check::finding;
use mbos_client::model::governance::Draft;
use mbos_client::model::proto::{Entry, Reply, Request};
use mbos_client::model::semantic::{Properties, Value};
use mbos_client::{Asked, Client, Failure};
use vibe_rt::println;

vibe_rt::entry!(main);

// Built against version 1 of the contract; with another one it does not build.
const _: () = assert!(mbos_client::PROGRAM_CONTRACT == 1);

fn text(fields: &Properties, name: &str) -> Option<String> {
    match fields.get(name)? {
        Value::Text(t) => Some(t.clone()),
        Value::Integer(n) => Some(format!("{n}")),
        Value::Boolean(_) | Value::Reference(_) => None,
    }
}

/// What a field can hold (docs/PROGRAMS.md).
const NAME: usize = 64;
const VALUE: usize = 1024;

/// The fields with every finding written in, and how many of them are new.
fn checked(fields: &Properties) -> (Properties, usize) {
    let (mut out, mut new) = (fields.clone(), 0);
    for name in fields.keys() {
        let Some(value) = text(fields, name) else {
            continue;
        };
        let min = text(fields, &format!("{name}_min"));
        let max = text(fields, &format!("{name}_max"));
        let Some(said) = finding(&value, min.as_deref(), max.as_deref()) else {
            continue;
        };
        println!("limit-check: {name}: {said}");
        let said = Value::Text(said);
        let field = format!("{name}_check");
        if field.len() > NAME || matches!(&said, Value::Text(t) if t.len() > VALUE) {
            println!("limit-check: {name}: too long to write down");
            continue;
        }
        if out.get(&field) != Some(&said) {
            out.insert(field, said);
            new += 1;
        }
    }
    (out, new)
}

fn look(c: &mut Client, e: &Entry) -> Result<(), Failure> {
    let (_, fields, _) = c.properties(e.id, e.rev)?;
    let (fields, new) = checked(&fields);
    if new == 0 {
        println!("limit-check: nothing new to propose for object {}", e.id);
        return Ok(());
    }
    let asked = Asked::Change(Draft {
        properties: Some(fields),
        ..Draft::default()
    });
    let why = "values compared with their limits";
    let (token, affects) = c.agent_preview(e.id, e.rev, &asked, why)?;
    let n = c.agent_propose(e.id, e.rev, &asked, why, token)?;
    println!(
        "limit-check: object {} revision {}: affects {}, proposal {n}",
        e.id,
        e.rev,
        affects.len()
    );
    Ok(())
}

fn main() -> i32 {
    let Some(mut c) = Client::from_startup() else {
        println!("limit-check: started without a channel");
        return 1;
    };
    let given = match c.call(&Request::List) {
        Ok(Reply::Listing(v)) => v,
        other => {
            println!(
                "limit-check: cannot read what was granted: {:?}",
                other.err()
            );
            return 1;
        }
    };
    println!("limit-check: may read {} documents", given.len());
    for e in &given {
        if let Err(f) = look(&mut c, e) {
            println!("limit-check: object {}: {f:?}", e.id);
        }
    }
    0
}

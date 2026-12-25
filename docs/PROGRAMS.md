# Programs beside the system

How a program that is not part of MBOS works with its documents. This is the whole contract, version 1
(`mbos_client::PROGRAM_CONTRACT`). It covers one kind of program: an **agent**, which reads what a
person gave it and proposes; it never changes anything itself
([ADR-0033](adr/0033-arm64-governed-agents.md), [ADR-0035](adr/0035-programs-beside-the-system.md)).

## What the program gets

A person opens **Agent grants**, gives a name, picks one document and the program, and presses **Give and
start**. The program starts with one channel and nothing else of MBOS:

```rust
let mut c = mbos_client::Client::from_startup().ok_or("started without a channel")?;
```

| It may | With |
|---|---|
| list what it was given, search it | `call(&Request::List)`, `Request::Search` |
| read text, files, fields, links, type, history | `read`, `read_bytes`, `properties`, `schema`, `Request::History` |
| ask what depends on a document, among those it was given | `trace`, `impact` |
| ask what a change of its own would affect, and get a token | `agent_preview` |
| propose exactly that change, or a message to send | `agent_propose`, with the token |

Everything else is refused. Documents it was not given do not exist for it: links to them are left out
and impact does not count them.

## What it must expect

- **A proposal is not a change.** It waits in Approvals. If the document requires approval, the person who
  gave the grant cannot be the one who approves.
- **The token is for one candidate at one moment.** If anything changed meanwhile, `agent_propose` is
  refused: preview again.
- **The grant can end** at any moment. Then lists come back empty, every other call is refused, and what
  waited is withdrawn.
- **Sizes.** At most 4 proposals of one agent wait together, and 8 of all the agents of a person. A document
  has text up to 1 MB and 32 fields; a field has a name of up to 64 bytes and a value of up to 1,024; a message to send
  has up to 4,096.
- The program is Rust without the standard library, on vibeOS (`vibe-rt`), with the crates of the tree and no
  others.

**Not promised:** isolation. The grant limits documents, not the program, which can open files in Home and
the network. Add only programs you have read.

## Where it lives

Outside `arm64/`, in a git repository of its own or, like the first one, in a directory of this one that
the core never builds. [`programs/programs.lock`](../programs/programs.lock) names the repository, the **commit** and the
directory; the program is taken from that commit, not from the files at hand. It is one package that builds one
program of the same name, one that MBOS does not have; no build script, no crate from outside the tree. Anything
else is refused (`python3 arm64/programs-test.py STAGE` tries). The program states the
version of the contract it was written for, and does not build with another:

```rust
const _: () = assert!(mbos_client::PROGRAM_CONTRACT == 1);
```

```sh
stage=$(MBOS_PROGRAMS=1 bash arm64/stage.sh)
(cd "$stage" && cargo xtask build --release)
python3 arm64/walkthrough.py --stage "$stage" --program limit-check
```

Without `MBOS_PROGRAMS` the tree, and so a release, has none of them. To move a pin: commit the program, then put
that commit in the lock.

## The first one: limit-check

[`programs/limit-check`](../programs/limit-check/src/main.rs) does what the core does not: it compares a value with a
limit. A document with `capacity_wh = 170` and `capacity_wh_min = 187.5` gets the proposal
`capacity_wh_check = NOT MET: 170 is below 187.5`, for a person to accept or refuse. Numbers are compared exactly; what is
not a plain number is said to be not compared.

What it could not do for want of something in MBOS is in the [ROADMAP](ROADMAP.md#needs), under its name:
examples say what is missing, and the core does not grow by guessing.

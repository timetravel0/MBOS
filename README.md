# MBOS — Model-Based Operating System

**Everything is a model. Everything is connected. Every governed change is traceable.**

MBOS is a research project exploring an operating environment built on Model-Based Systems Engineering (MBSE) and Authoritative Source of Truth (ASOT). Its goal is to make information, dependencies, policies and executable behavior first-class system resources.

## Status
Architecture baseline v0.0.1 published; v0.1 host Rust prototype candidate available, not yet verified. Independent kernel research follows.


## Documentation
- [Manifesto](docs/MANIFESTO.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Metamodel](docs/METAMODEL.md)
- [Requirements](docs/REQUIREMENTS.md)
- [Use cases](docs/USE_CASES.md)
- [Roadmap](docs/ROADMAP.md)
- [Security](docs/SECURITY.md)
- [Prior art](docs/PRIOR_ART.md)
- [Host-first decision](docs/adr/0001-host-first.md)
- [Licensing](docs/LICENSING.md)
- [Contributing](CONTRIBUTING.md)

MBOS does not claim SysML conformance or novelty of its individual mechanisms. Its research hypothesis is that integrating them into an operating environment yields measurable benefits.


## Quick start — v0.1 prototype candidate

**Current status:** core implementation, baseline resolution, journal replay and interrupted transaction tests passed on Linux at commit 8bf6b25; final acceptance coverage is being expanded. This is a host CLI, not a bootable OS.

### 1. Download and build

Prerequisites: Git, current stable Rust and Cargo (https://rustup.rs/), a native C compiler and linker for bundled SQLite. Intended initial environment: Linux or macOS with a POSIX shell; Windows users may use WSL. Platform compatibility is not yet certified. Repository access is required while private. Initial Cargo build requires dependency downloads.

```sh
git clone https://github.com/timetravel0/MBOS.git
cd MBOS
rustup show
cargo build
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

Expected: build exits 0; the integration suite passes (document thread, validation, replay and interrupted transaction; crash_worker is a subprocess helper); lint exits 0 if no warnings. Both test and lint commands passed in [CI run 1](https://github.com/timetravel0/MBOS/actions/runs/47223167890) for commit 02236ac; this is historical evidence, not verification of later changes. See [CI runs](https://github.com/timetravel0/MBOS/actions).

### 2. Run the complete document-thread demonstration (UC-01)

Use a fresh temporary database for every run. Execute from the repository root in a POSIX shell:

```sh
DEMO_DIR=$(mktemp -d)
DB="$DEMO_DIR/demo.db"
cargo run -- "$DB" put budget data 0 '{"value":50000}'
cargo run -- "$DB" put report document 0 '{"text":"Budget","refs":[{"id":"budget","field":"value","rev":null}]}'
cargo run -- "$DB" put contract document 0 '{"text":"Budget","refs":[{"id":"budget","field":"value","rev":1}]}'
cargo run -- "$DB" put budget data 1 '{"value":60000}'
cargo run -- "$DB" resolve report
cargo run -- "$DB" resolve contract
cargo run -- "$DB" impact budget
cargo run -- "$DB" baseline approved
cargo run -- "$DB" history budget
cargo run -- "$DB" restore budget 1 2
cargo run -- "$DB" resolve report
cargo run -- "$DB" get budget 2
cargo run -- "$DB" resolve report approved
```

| Step | Expected result |
|---|---|
| First three put commands | Each returns revision 1 |
| Update budget | Returns revision 2 |
| Resolve report | resolved[0].value = 60000; rev = 2 |
| Resolve contract | resolved[0].value = 50000; rev = 1 |
| Impact budget | JSON array ["report"] |
| Baseline approved | {"budget":2,"contract":1,"report":1} |
| History before restore | Two revisions with values 50000 and 60000 |
| Restore | Returns revision 3 |
| Resolve report after restore | value = 50000; rev = 3 |
| Get budget revision 2 | [2,"data",{"value":60000}] |
| Resolve report against approved baseline | value = 60000; rev = 2 |

Each invocation starts a new process and reopens the database; this demonstrates normal restart persistence, not crash recovery or event replay.

### 3. Negative tests

After the preceding demo:

```sh
cargo run -- "$DB" put budget data 1 '{"value":123}'
cargo run -- "$DB" put budget data 3 '{"other":1}'
cargo run -- "$DB" baseline approved
cargo run -- "$DB" get budget
```

The first three commands must exit nonzero (revision conflict, broken floating reference, duplicate baseline respectively); the last must still return revision 3 with value 50000. 

### 4. Recovery and replay

```sh
cargo test --test thread interrupted_transaction_is_not_visible
cargo test --test thread replay_preserves_history_and_baselines
cargo run -- "$DB" replay "$DEMO_DIR/rebuilt.db"
cargo run -- "$DEMO_DIR/rebuilt.db" resolve report approved
cargo run -- "$DEMO_DIR/rebuilt.db" history budget
```

Expected: both tests pass; replay returns 6 journal records for the complete demo (five object writes plus one baseline). The rebuilt report against approved baseline resolves to 60000 and budget history has three revisions. Replay requires an empty destination. The crash test exits a subprocess during an uncommitted SQLite transaction; it does not simulate physical power loss.

### 5. Record verification

Record the output of `git rev-parse HEAD`, `rustc --version`, `cargo --version`, host OS, command exit codes and test output in the relevant [GitHub issue](https://github.com/timetravel0/MBOS/issues). Redact private paths and secrets. A failed check means the milestone remains open.

Known limitations: no authenticated authorization, cryptographic integrity, export/import or bootable kernel. See [prototype details](docs/PROTOTYPE.md) and [requirements](docs/REQUIREMENTS.md).

## How to test every milestone

Future rows specify proposed acceptance scenarios, not executable instructions for features that do not exist yet. Before each milestone is declared complete, replace its planned instructions with exact runnable commands, prerequisites, expected output and linked verification evidence in this README.

| Milestone | Status | Acceptance demonstration |
|---|---|---|
| v0.0.1 — Architecture | Published | Read linked docs; inspect requirement IDs, ADR and JSON example |
| v0.1 — Truth Engine | Candidate, core CI verified | Run Quick start above; core CI passed; final acceptance checks below |
| v0.2 — Model API | Planned | Create/query through API; reject unauthorized write; export/import preserving IDs |
| v0.3 — Workspace | Planned | Edit a fact in UI; inspect floating and pinned documents and impact view |
| v0.4 — Execution | Planned | Run a modeled workflow; reject invalid transition; reconcile observed state |
| v0.5 — AI adapters | Planned | Link agent output to source revisions; reject unauthorized actions; detect stale output |
| v0.6 — Boot experiment | Planned | Build or download image; boot in QEMU; exercise model API on independent kernel |
| v1.0 — Research release | Planned | Reproduce release build and run linked acceptance suite; publish benchmark and limitations |

**Definition of Done:** Download → Build → Run → Test → Verify. Every milestone must document supported environments, exact commands, expected outputs and failure cases, requirement traceability, known limitations and actual test evidence for the release commit. For bootable milestones include image checksums, QEMU commands, expected console output and shutdown instructions. No passing status without evidence.

## Verification evidence — core v0.1

[Run 5](https://github.com/timetravel0/MBOS/actions/runs/47224812425) tested commit `8bf6b25289f636b4858e6a0f0882c38d53a69959` on Linux x86-64 with Rust 1.100.1. Cargo reported 5 passed, 0 failed (including one subprocess helper); Clippy passed with warnings denied. This verifies the tested core, not every acceptance criterion or later commit.

Final acceptance tests: run `cargo test --test thread` and `cargo test --test cli`. The additional tests cover identity across rename-like payload changes, deduplicated transitive impact and the complete CLI workflow with independent processes. Their results must be recorded after CI completes.

# MBOS — Model-Based Operating System

**Everything is a model. Everything is connected. Every governed change is traceable.**

MBOS is a research project exploring an operating environment built on Model-Based Systems Engineering (MBSE) and Authoritative Source of Truth (ASOT). Its goal is to make information, dependencies, policies and executable behavior first-class system resources.

## Architectural mandates

Secure by design and OS-level model governance are mandatory. MBOS is not intended to be merely a semantic web application: model policy must govern real runtime resources through a platform-enforced reference monitor. The current Linux-based local prototype does not yet provide complete mediation or authenticated multiuser isolation. See [ADR-0012](docs/adr/0012-secure-model-native-os.md), [Security](docs/SECURITY.md) and [Roadmap](docs/ROADMAP.md).

## Status
v0.1 host Truth Engine passed CI run 6 at aacaddf. v0.1.1 bootable Linux-based appliance: boot smoke test passed on branch `asot-core` at ee5d118 (run 47228613046). Independent kernel remains a later milestone.


## Boot MBOS in a virtual machine — v0.1.1 candidate

The first autonomous environment is a Linux-based appliance, not an independent kernel. It requires no Rust installation on the machine running a downloaded bundle. The bundle is a Linux kernel and initramfs, not an ISO. The verified previous boot bundle is available from [run 7](https://github.com/timetravel0/MBOS/actions/runs/47229359671/artifacts/15784593591). The v0.1.2 usability build passed [boot run 8](https://github.com/timetravel0/MBOS/actions/runs/47232219651) and [host run 14](https://github.com/timetravel0/MBOS/actions/runs/47232219567) at 81d7976.

### Download and launch (Linux x86-64)

After [MBOS boot image](https://github.com/timetravel0/MBOS/actions) completes successfully, download its `mbos-x86_64-boot` artifact (GitHub access required), extract the three files into `dist/` inside a checkout of this repository, then:

```sh
sudo apt-get install qemu-system-x86 e2fsprogs
bash boot/run.sh
```

Expected console: `MBOS BOOT OK` and shell prompt. No networking is enabled. The runner creates a 128 MiB persistent data disk on first launch; it never formats an existing disk.

```sh
mbos help
mbos demo
mbos put proof data 0 '{"value":271828}'
mbos shutdown
```

On the host run `bash boot/run.sh` again. In the guest run `mbos get proof`: expect revision 1 and value 271828. Exit with `mbos shutdown`. QEMU emergency exit: Ctrl-A then X (unclean shutdown). Use a fresh disk for first-run tests; set MBOS_DISK to another path on the host to isolate tests.

### Build and test from source (Ubuntu x86-64)

```sh
sudo apt-get update
sudo apt-get install linux-image-generic busybox-static musl-tools cpio qemu-system-x86 e2fsprogs kmod zstd xz-utils libfuse3-dev fuse3 pkg-config
sudo chmod a+r /boot/vmlinuz-*
rustup target add x86_64-unknown-linux-musl
CC_x86_64_unknown_linux_musl=musl-gcc bash boot/build.sh
python3 boot/smoke.py
```

Expected final marker: `MBOS BOOT + PERSISTENCE PASS`. The smoke test uses its own temporary disk, boots twice and verifies persistence. `dist/SHA256SUMS` is checked before every launch. Kernel and matching modules come from the build host; this is a repeatable procedure, not yet a bit-for-bit reproducible image. Requires Python 3 for the smoke test. No macOS/Windows boot support has been verified.

## v0.1.2 usability — verified at 81d7976 — no JSON required

The new boot artifact includes a standalone `run.sh`. After successful CI for this candidate, extract all four files into a fresh directory on Ubuntu Linux, install QEMU and e2fsprogs, then run `bash run.sh`. No repository checkout or Rust toolchain is required. Verify the supplied checksums before execution with `sha256sum -c SHA256SUMS`. Existing data disks are never reformatted; use a new disk when switching from a pre-schema-4 database. To back up, shut down cleanly and copy data.img to a safe location.

In the guest, on a fresh data disk:

```sh
mbos create budget
mbos set budget value 50000
mbos document report 'Budget report'
mbos link report budget value
mbos document contract 'Approved quotation'
mbos link contract budget value 2
mbos set budget value 60000
mbos list
mbos resolve report
mbos resolve contract
mbos baseline approved
mbos baselines
mbos verify
mbos shutdown
```

Expected: report shows 60000, contract 50000; three objects and approved baseline appear; verify returns a head digest. Restart with the same disk and repeat the resolve commands. Duplicate links and invalid object types must fail without altering the store. Values parse as JSON scalars/structures when valid, otherwise plain strings. To force a string such as a numeric identifier, pass a quoted JSON string (e.g. `'"001"'`). Actor identity remains declared, not authenticated.

Host test: `cargo test --locked --test usability`. Guest test: `python3 boot/smoke.py`. Both must pass before promoting this candidate. Boot artifacts from previous runs do not contain these new commands.

## v0.1.3 stabilization — CI verified

In the guest run `mbos workspace` for a guided menu; choose 0 to return to the shell. Create a data object, set its field, create a document, link the field and read the document using menu choices 2, 3, 4, 6, 7. No JSON is necessary. `mbos status` lists schema, actor, counts and journal head.

Create a verified backup with `mbos backup first`. Expected: MBOS BACKUP OK and /mnt/data/backups/first.db. Backups are on the same disk; copy the entire disk after a clean shutdown for independent protection. Verify a backup with `mbos-core /mnt/data/backups/first.db verify`. To recover without overwriting existing data, use a new destination: `mbos-core /mnt/data/backups/first.db replay /mnt/data/recovered.db`, then `mbos-core /mnt/data/recovered.db verify`. This does not switch the active workspace automatically.

Render and verify now use a single SQLite read snapshot. The rendered manifest head identifies the snapshot of the journal (not necessarily the baseline creation event). Files are static projections, not a live filesystem. Test with `cargo test --locked --all-targets` and `python3 boot/smoke.py`. Verified at 21d0278: [host run 16](https://github.com/timetravel0/MBOS/actions/runs/47233554854), [boot run 10](https://github.com/timetravel0/MBOS/actions/runs/47233554837).

## v0.1.4 candidate — model-native documents

Use a fresh guest database or unique object IDs:

```sh
mbos create cost
mbos set cost amount 50000
mbos template offer 'Budget: {{cost:amount}} GBP. Approved: {{cost:amount@2}} GBP.'
mbos baseline initial
mbos set cost amount 60000
mbos read offer
mbos read offer initial
mbos render /mnt/data/offer-view
cat /mnt/data/offer-view/offer.md
mbos impact cost
mbos verify
```

Expected: live prose says 60000 and approved says 50000; baseline prose contains 50000 in both positions. Rendered Markdown starts with the same live prose. Impact lists offer. Edit using `mbos edit-template offer 'New budget: {{cost:amount}}'`; references are regenerated atomically. Invalid or nonexistent references fail the entire write. Tokens are explicit top-level fields; repeated identical tokens share one reference. Existing ordinary documents are unchanged. New template documents use schema 4 but older binaries do not enforce template semantics: do not downgrade a workspace containing templates. This is a static file projection, not a mounted filesystem. No recursive text evaluation; strings are inserted verbatim. Host test: `cargo test --locked --test templates`. Guest test: `python3 boot/smoke.py`. Host CI passed at 1a4c226 ([run 17](https://github.com/timetravel0/MBOS/actions/runs/47265724052)); guest verification was pending at last check.

## v0.1.5 candidate — live ModelFS

After a successful boot build, open the guest and use a fresh workspace or unique IDs:

```sh
mbos create price
mbos set price amount 50
mbos template quote 'Live {{price:amount}}; frozen {{price:amount@2}}'
mbos mount
ls /model
cat /model/quote.md
mbos set price amount 60
cat /model/quote.md
echo bad > /model/quote.md
mbos unmount
mbos shutdown
```

Expected: first read shows Live 50; frozen 50, second read Live 60; frozen 50. File writes fail with a read-only filesystem error. `/model/price.json` contains latest data. No explicit render is needed. Each open holds a private byte snapshot; a subsequent open observes the new committed state. Directory is flat, Linux-only and read-only. Do not use ModelFS as an authentication boundary; guest is privileged. ModelFS invokes the core per operation; 16 MiB per request limit, not optimized for bulk data. A single file read is consistent; multiple file opens are not a workspace-wide transaction. Use render with a baseline for frozen multi-file exports. No schema change. Mount is opt-in; unmount before shutdown.

Build prerequisites now include libfuse3-dev, fuse3 and pkg-config. `cargo test --locked --test model_files` validates the engine view; `python3 boot/smoke.py` additionally mounts the actual kernel FUSE filesystem, checks live updates, rejects direct writes and reboots. Verified v0.1.5 at 3ed5030: [host run 18](https://github.com/timetravel0/MBOS/actions/runs/47266095305), [boot run 12](https://github.com/timetravel0/MBOS/actions/runs/47266095310).

## v0.2.0 candidate — Local Graphical Workspace

After candidate CI succeeds, download the corresponding boot artifact and extract all four files. On Ubuntu with QEMU and e2fsprogs installed:

```sh
sha256sum -c SHA256SUMS
bash run.sh
```

Open http://127.0.0.1:8080 on the host. Copy the temporary token printed after MBOS WEB READY in the guest console into the login dialog. Create a Data object called budget with amount 50, then a Document called report. Enable template mode and insert a live reference to budget.amount. Save, change budget to 60, and refresh the report preview. Create a baseline, inspect history and impact, and verify the journal. Shut down via the guest console using `mbos shutdown`.

The interface is a dependency-free responsive HTML/CSS/JS prototype served by the Rust core. The model API accepts only explicit operations and expected revisions. The browser never accesses SQLite or chooses its actor. One local actor, ephemeral 256-bit token, same-origin checks, bounded HTTP requests, no CORS, no LAN binding. HTTP is unencrypted and intended only for a trusted local host. Do not forward the port or expose it to the LAN. This is not production authentication; multiuser identities, sessions, TLS, rate limiting and authorization policies are future gates. For offline boot use `MBOS_WEB=0 bash run.sh`; change the local port with MBOS_WEB_PORT=8081.

Host API test: `cargo test --locked --test web`. Guest end-to-end API test: `python3 boot/web_smoke.py` after building the image. Expected marker MBOS WEB GUEST PASS. Browser manual acceptance as above; no browser automation yet. Existing ModelFS and boot regression tests remain mandatory. Host and QEMU API verified at e464f40: [host run 19](https://github.com/timetravel0/MBOS/actions/runs/47267793345), [boot run 13](https://github.com/timetravel0/MBOS/actions/runs/47267793344).

## v0.2.1 candidate — browser acceptance and portability

The Model API now lives in src/model_api.rs, independent of the HTTP transport, but still relies on Store/SQLite. Actor is supplied by the trusted caller, never the JSON request. Host test: `cargo test --locked --test model_api`. Browser test (Linux, Python 3 and Chromium prerequisites):

```sh
cargo build --locked
python3 -m venv /tmp/mbos-browser
/tmp/mbos-browser/bin/pip install playwright==1.51.0
/tmp/mbos-browser/bin/python -m playwright install --with-deps chromium
/tmp/mbos-browser/bin/python workspace/browser_test.py
```

Expected MBOS BROWSER PASS: login, create and edit data, insert a document reference, save, update source, observe new resolved text, mobile-width layout and verify journal. CI pending for this candidate. LAN remains disabled. Independent kernel design and staged acceptance gates are in [ADR-0009](docs/adr/0009-kernel-independence.md).

## Ontology Engine v0.2.2 candidate

Ontologies are first-class journaled objects, not configuration outside ASOT.
Instances pin an ontology revision, declare a stable type and contain validated
properties and typed relations. A new schema revision does not silently migrate
existing instances. Only the instance authority may explicitly revise its schema
pin. Existing data/document kinds remain supported. New kinds cannot be replayed
by older binaries; do not downgrade a workspace containing them.

From the repository on the host:

```sh
cargo build --locked
DB=$(mktemp -d)/ontology.db
MBOS_ACTOR=steward target/debug/mbos "$DB" ontology business 0 examples/ontology/business.json
MBOS_ACTOR=engineering target/debug/mbos "$DB" instance p42 0 examples/ontology/project.json
MBOS_ACTOR=finance target/debug/mbos "$DB" instance budget 0 examples/ontology/budget.json
target/debug/mbos "$DB" ontologies
target/debug/mbos "$DB" impact p42
target/debug/mbos "$DB" verify
cargo test --locked --test ontology
```

Expected: three revisions numbered 1, impact contains budget, verify reports
three records and valid head. Tests exercise invalid dates, missing properties,
units as declared metadata, wrong types, enum and range violations, wrong relation
targets/cardinality, unauthorized edits, schema revision pinning and replay.
Unit conversion, identity matching, inheritance, cross-ontology relations,
nested field references, ontology-wide steward policy, semantic trace queries
and AI import remain future work. Units are labels on numeric properties, not a
dimensional arithmetic system. Relation targets must already exist; multi-object
creation and mandatory cycles need future batch transactions. The current GUI
has a JSON editor, not a visual ontology designer. CI pending. Browser runner
pinned to Ubuntu 24.04 after Playwright failed on ubuntu-latest (26.04).

## Integrated semantic import candidate

The ontology engine now supports single inheritance, inherited property constraints,
stable ancestry, bounded revision-aware bidirectional trace, typed property
references in native documents, and a transactional semantic import proposal
contract. The host optional local Ollama planner generates an untrusted JSON plan
from UTF-8 text plus the current ontology catalog. No AI call is needed for CI.

```sh
cargo build --locked
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

The semantic test covers exact source spans, ontology + instance + document
creation, preview rollback, approved atomic commit, idempotent reimport, stale
plan rejection, trace, live/pinned baseline render and journal replay.
For an optional local AI evaluation, with Ollama already installed and a model
already available, run:

```sh
DB=$(mktemp -d)/workspace.db
python3 tools/semantic_planner.py "$DB" input.txt plan.json --model YOUR_LOCAL_MODEL
target/debug/mbos "$DB" import-preview plan.json
# Review the full plan, source anchors, conflicts, and preview result.
target/debug/mbos "$DB" import-commit plan.json APPROVED_PLAN_HASH
target/debug/mbos "$DB" trace DOCUMENT_ID
target/debug/mbos "$DB" verify
```

Replace placeholders with actual values. A nonempty unresolved list blocks
import. The same actor must preview and commit; only current object authorities
may update existing objects. Multi-authority approval orchestration is not
implemented. Operations are ordered and targets must already exist; mandatory
cycles in a new batch remain unsupported. The workspace has a JSON plan preview
and commit entry point; the AI planner runs on the host, not inside the guest.
Original UTF-8 bytes are preserved in immutable artifact revisions. Anchors
prove that a quote exists, not that the AI's interpretation is correct. Review
the complete proposal before approval. No PDF/DOCX/OCR, general OWL reasoning,
automatic cross-ontology equivalence, semantic coverage or predictive rules
are claimed. CI and live AI evaluation are separate; no live AI evaluated yet.

## v0.3 Semantic Operating Environment — integrated candidate

Install the native starter ontology (one namespace, not independent interoperable
OWL packages):

```sh
cargo build --locked
DB=$(mktemp -d)/semantic.db
target/debug/mbos "$DB" ontology native 0 examples/ontology/native.json
target/debug/mbos "$DB" ontologies
cargo test --locked --test v03 --test semantic --test ontology
python3 tools/test_document_extract.py
```

The host planner now accepts TXT, Markdown, DOCX, XLSX and text PDF (PDF requires
pdftotext from poppler-utils). It preserves original bytes in a bounded immutable
artifact and produces canonical extracted text with paragraph/page/cell labels.
DOCX body only, XLSX raw worksheet names and values/formula text, PDF text layer
only; no OCR, layout fidelity, embedded objects, formula evaluation or complete
document semantics. Original max 8 MiB, extracted text max 1 MiB, web API plan
size remains 64 KiB: larger plans use CLI. Optional local Ollama planner:

```sh
python3 tools/semantic_planner.py "$DB" input.docx plan.json --model YOUR_LOCAL_MODEL
target/debug/mbos "$DB" reconcile plan.json
target/debug/mbos "$DB" import-preview plan.json
# Review all source anchors and changes; copy exact approval hash.
target/debug/mbos "$DB" import-commit plan.json APPROVAL_HASH
target/debug/mbos "$DB" trace DOCUMENT_ID
target/debug/mbos "$DB" verify
```

New commands what-if ID EXPECTED PAYLOAD.json, coverage RULE.json [BASELINE],
reconcile PLAN.json. Coverage rule is an explicit ontology/subject_type/relation
triple; evidence properties subject_id, subject_rev, result are evaluated against
the selected revision. What-if validates a proposed write then rolls back and
reports field changes, conservative transitive dependencies and schema migration
review. It does not predict physical effects. Stable identity constraints are
optional per concrete type, exact keys, immutable values; fuzzy matching and
cross-ontology equivalence remain review tasks. JSON Workspace actions expose
these operations; no full graphical ontology designer or in-guest AI yet.

This is an integrated candidate, not a passed v0.3 release. Full 10-document
live-AI evaluation, multi-authority authentication, general ontology reasoner,
durable revalidation workflow, ontology package composition, source-format
fidelity and browser/guest end-to-end semantic acceptance remain gates.

## AI providers — Codex, Claude Code and Ollama

See [AI integration](docs/AI_INTEGRATION.md) for local MCP setup, read/preview tools, explicit provider proposal exchange and data-sharing boundaries. Tests: `python3 tools/test_mbos_mcp.py` and `python3 tools/test_semantic_planner.py`. Live clients are not yet verified.

## v0.3 release candidate acceptance

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --test acceptance_v03
python3 tools/test_document_extract.py
python3 tools/test_mbos_mcp.py
python3 tools/test_semantic_planner.py
```

Ten-document deterministic acceptance creates one project and ten native
documents, checks preview rollback, what-if, baseline, restart, replay and
classification. Browser acceptance now includes file/JSON import review.
The agent token is distinct from the Workspace token and server-enforced
read/preview only. Copy only MBOS AGENT TOKEN to MBOS_AGENT_TOKEN.
No live Codex/Claude calls or external charges are part of CI. Release
promotion requires live client acceptance and mixed-format quality evaluation.
See updated roadmap for remaining gates; do not treat this candidate as
full ASC-10 compliance or production multiuser security.

## Secure runtime candidate (Linux, isolated test VM only)

```sh
cargo build --locked
sudo python3 tools/runtime_acceptance.py
```

Expected: MBOS RUNTIME UID + ISOLATION + REVOCATION PASS and MBOS SEMANTIC PROJECTION + SERVICE LIFECYCLE PASS. The fixture copies the binary to a root-owned temporary directory; the runtime rejects untrusted executable ancestry. See ADR-0014 for the restricted document and fixed-worker service contract. The test uses a
fresh temporary private DB, separate Linux UIDs, denial of direct database
reads, spoofed actor rejection, stale write denial, policy revocation and
restart. It requires root inside a disposable Linux VM or CI runner.
No changes to system users or persistent services.

See [ADR-0013](docs/adr/0013-local-reference-monitor.md). This is separate
from the legacy Workspace and does not provide production security, AI
sandboxing or complete mediation. Do not expose it on LAN.

## Governed runtime proposals and isolated workers

The secure runtime MCP bridge uses the caller's Linux UID and exposes read,
semantic_read, render and propose only. Run under a dedicated non-root UID:

```sh
python3 tools/mbos_runtime_mcp.py /absolute/path/broker.sock --allow-context
```

Root grants read/propose per resource via policy-replace; proposal-review and
proposal-approve are root-only and require the current review head. Policy
changes invalidate pending proposals. Fixed worker readiness requires x86-64
Linux seccomp. This is not a general application sandbox.

The offline bundle verifier requires a separately provisioned trusted public key
and a signed SHA256SUMS manifest: bash tools/verify_bundle.sh dist trusted.pem.
It does not establish a hardware secure boot chain. See ADR-0015.

## Unified v0.4 runtime candidate

```sh
MBOS_SECURE=1 bash boot/run.sh
```

Expected console marker: MBOS SECURE BOOT OK. No network interface or legacy
web service in this mode. The console is a trusted root administrator, not an
authenticated graphical user session. Fresh dedicated store on the data disk.

```sh
mbos runtime '{"op":"create","id":"project","expected":0,"payload":{"budget":50000}}'
mbos runtime '{"op":"read","id":"project"}'
mbos runtime '{"op":"model-admin","request":{"op":"verify"}}'
mbos shutdown
```

Native app manifests are installed through app-preview and app-put with exact
approval and head. See examples/runtime/model-explorer.json; policy grants
must exist before a running app is installed. Five console roles are provided
by tools/native_workspace.py; all operations use broker IPC. The app worker is
a fixed readiness process, not arbitrary application execution. Run the
integrated fixture only in a disposable Linux VM after implementation:
sudo python3 tools/runtime_acceptance.py; python3 boot/secure_smoke.py.
See ADR-0016 for exact scope and remaining release gates.

## Local secure graphical Workspace candidate

On an existing authenticated Linux desktop, with Python Tk installed and a
running protected broker, launch under a granted non-root UID:

```sh
python3 tools/secure_workspace.py /absolute/path/broker.sock
```

The client never opens SQLite or uses HTTP. Model Explorer, Document Studio,
System Manager, Security Center and AI Control Center expose restricted
operations. Administrator provisioning and approval stay on the trusted
console. The guest still has a serial console, not a graphical login.
The app-call operation runs a bounded fixed computation in the isolated
worker; arbitrary executable applications remain unsupported.
See ADR-0017. No manual intermediate tests executed.

## Documentation
- [Manifesto](docs/MANIFESTO.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Metamodel](docs/METAMODEL.md)
- [Requirements](docs/REQUIREMENTS.md)
- [Use cases](docs/USE_CASES.md)
- [ASOT Challenge Suite — 10 comparative acceptance scenarios, including AI semantic document import](docs/ASOT_CHALLENGE_SUITE.md)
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
git clone -b asot-core https://github.com/timetravel0/MBOS.git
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

### 4b. Authority (ASOT)

Each object is owned by the actor that created it. The CLI actor is `MBOS_ACTOR` (default `local`). Continuing the demo:

```sh
MBOS_ACTOR=intruder cargo run -- "$DB" put budget data 3 '{"value":1}'
cargo run -- "$DB" authority budget
cargo run -- "$DB" transfer budget 3 finance
cargo run -- "$DB" put budget data 4 '{"value":70000}'
MBOS_ACTOR=finance cargo run -- "$DB" put budget data 4 '{"value":70000}'
```

Expected: the first command exits nonzero with `not the authority`; `authority` returns `"local"`; `transfer` returns revision 4; the next `put` as `local` exits nonzero; the `put` as `finance` returns revision 5. Identity is declared, not authenticated ([ADR-0004](docs/adr/0004-object-authority.md)).

### 4c. Integrity (hash-chained journal)

```sh
cargo run -- "$DB" verify
cargo run -- "$DB" head
cargo run -- "$DB" history budget
```

Expected: `verify` returns `{"head": "<64 hex>", "records": N}` and exits 0; `head` returns the same digest; each history record has `ts`, `prev` and `digest`, and each `prev` equals the previous record's `digest`. Any edit to the journal or the projections makes `verify` exit nonzero (`digest mismatch`, `chain broken` or `projections differ`). Store `head` elsewhere to detect a complete rewrite ([ADR-0005](docs/adr/0005-journal-integrity.md)).

### 4d. File view (models as files)

```sh
cargo run -- "$DB" render "$DEMO_DIR/view"
cargo run -- "$DB" render "$DEMO_DIR/view-approved" approved
cat "$DEMO_DIR/view/report.md" "$DEMO_DIR/view-approved/report.md"
cat "$DEMO_DIR/view/.mbos-manifest.json"
```

Expected: each `render` returns `{"dir": ..., "files": 3, "head": ...}`. `view/report.md` contains ``- `budget.value` = 70000 (revision 5)`` (after section 4b); `view-approved/report.md` contains ``= 60000 (revision 2)``. The manifest lists `budget.json`, `contract.md` and `report.md` with revision, authority and digest. Rendering into an existing directory exits nonzero. The view is read-only and a snapshot ([ADR-0006](docs/adr/0006-file-projection.md)).

### 5. Record verification

Record the output of `git rev-parse HEAD`, `rustc --version`, `cargo --version`, host OS, command exit codes and test output in the relevant [GitHub issue](https://github.com/timetravel0/MBOS/issues). Redact private paths and secrets. A failed check means the milestone remains open.

Databases created before schema 2 (branch `asot-core`) are refused; recreate them. See [CHANGELOG](CHANGELOG.md).

Object IDs are limited to `A-Z a-z 0-9 . _ -` (max 128, not starting with `.`).

Known limitations: authority uses declared (not authenticated) identity; the hash chain is unsigned (tamper evidence only); cryptographic integrity, export/import or bootable kernel. See [prototype details](docs/PROTOTYPE.md) and [requirements](docs/REQUIREMENTS.md).

## How to test every milestone

Future rows specify proposed acceptance scenarios, not executable instructions for features that do not exist yet. Before each milestone is declared complete, replace its planned instructions with exact runnable commands, prerequisites, expected output and linked verification evidence in this README.

| Milestone | Status | Acceptance demonstration |
|---|---|---|
| v0.0.1 — Architecture | Published | Read linked docs; inspect requirement IDs, ADR and JSON example |
| v0.1 — Truth Engine | CI passed at aacaddf | Run host Quick start and acceptance tests |
| v0.1.1 — Boot appliance | Boot smoke test passed at ee5d118 (branch) | Boot QEMU, run demo, reboot and verify persistent object |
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

[CI run 6](https://github.com/timetravel0/MBOS/actions/runs/47225133205) passed at aacaddf, including the expanded acceptance suite. Boot appliance verification is separate and pending.

## Verification evidence — branch `asot-core` (steps 1–4)

At commit `ee5d118` on Linux x86-64 (GitHub Actions, stable Rust):
- [MBOS verification run 47228612793](https://github.com/timetravel0/MBOS/actions/runs/47228612793): `cargo test --all-targets` (12 library/integration tests plus the CLI workflow) and Clippy with warnings denied passed.
- [MBOS boot image run 47228613046](https://github.com/timetravel0/MBOS/actions/runs/47228613046): QEMU booted twice, ran the demo and printed `MBOS BOOT + PERSISTENCE PASS`. This is the first passing boot run; earlier runs, including `master` at 27eb3ba, crashed on an AVX instruction (see [CHANGELOG](CHANGELOG.md)).
- Every README command in sections 2–4d was also run locally on macOS (arm64, Rust 1.97.1) with the documented results.


The v0.1.3 build includes only the dependency closure of virtio_pci, virtio_blk and ext4 rather than copying the entire module tree. Kernel module compatibility and the smaller initramfs must be validated by the boot workflow. The guided menu is single-line text input, not a full-screen editor.

## Verification evidence — branch `asot-core` at a92ecdd

First fully green CI since d850c6e. Commits d850c6e–a1861be had failing CI (Browser acceptance, then Clippy on Linux), so the reference monitor acceptance did not run after f9b7cfb, and `boot/secure_smoke.py` never ran because of a YAML folding error in `boot.yml`.
- [MBOS verification run 47294676781](https://github.com/timetravel0/MBOS/actions/runs/47294676781): cargo test, Clippy (`-D warnings`), Linux reference monitor acceptance (`tools/runtime_acceptance.py`), document extraction fixtures and Playwright browser acceptance all passed.
- [MBOS boot image run 47294676758](https://github.com/timetravel0/MBOS/actions/runs/47294676758): boot + persistence, guest Workspace API and secure runtime boot smoke tests all passed.
- Browser acceptance was flaky (about 1 failure in 8 locally); after the fix it passed 15 of 15 local runs.

## Identity (ADR-0018)

Every journal record names its real author in `actor`. In the secure profile this is the Linux UID authenticated by the broker (`uid:N`, root = `runtime-admin`). Writes by non-owners require a `write` grant in `runtime-policy`, and `verify`/`replay` re-check them against the policy in force at that point. Check with `cargo test --test thread policy_` and, on Linux as root, `sudo python3 tools/runtime_acceptance.py` (expects the history of `project` to show actor `uid:61001`). The development profile (CLI, web, ModelFS) uses declared identities and is not a security boundary.

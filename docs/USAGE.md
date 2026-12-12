# MBOS usage and test manual

Detailed commands, expected outputs and failure cases for every feature. For what MBOS is and why, start from the [README](../README.md). Status: [ROADMAP](ROADMAP.md).

## Boot MBOS in a virtual machine

The first autonomous environment is a Linux-based appliance, not an independent kernel. It requires no Rust installation on the machine running a downloaded bundle. The bundle is a Linux kernel and initramfs, not an ISO. Download the `mbos-x86_64-boot` artifact from the latest successful [MBOS boot image run](https://github.com/timetravel0/MBOS/actions/workflows/boot.yml).

### Download and launch (Linux x86-64)

After [MBOS boot image](https://github.com/timetravel0/MBOS/actions) completes successfully, download its `mbos-x86_64-boot` artifact (GitHub access required), extract the three files into `dist/` inside a checkout of this repository, then:

```sh
sudo apt-get install qemu-system-x86 e2fsprogs
bash boot/run.sh
```

By default this boots the secure runtime profile with its web gateway (see [Runtime web gateway](#runtime-web-gateway-secure-profile-browser)). The commands below use the legacy v0.3 workspace: start it with `MBOS_SECURE=0 MBOS_WEB=0 bash boot/run.sh`.

Expected console: `MBOS BOOT OK` and shell prompt. No networking is enabled. The runner creates a 128 MiB persistent data disk on first launch; it never formats an existing disk.

```sh
mbos help
mbos demo
mbos put proof data 0 '{"value":271828}'
mbos shutdown
```

On the host run `MBOS_SECURE=0 MBOS_WEB=0 bash boot/run.sh` again. In the guest run `mbos get proof`: expect revision 1 and value 271828. Exit with `mbos shutdown`. QEMU emergency exit: Ctrl-A then X (unclean shutdown). Use a fresh disk for first-run tests; set MBOS_DISK to another path on the host to isolate tests.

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

## Usability — no JSON required

The new boot artifact includes a standalone `run.sh`. Extract all four files into a fresh directory on Ubuntu Linux, install QEMU and e2fsprogs, then run `bash run.sh`. No repository checkout or Rust toolchain is required. Verify the supplied checksums before execution with `sha256sum -c SHA256SUMS`. Existing data disks are never reformatted; use a new disk when switching from a pre-schema-4 database. To back up, shut down cleanly and copy data.img to a safe location.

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

Host test: `cargo test --locked --test usability`. Guest test: `python3 boot/smoke.py`. Boot artifacts from older runs may not contain these commands.

## Stabilization: guided menu, backup, snapshot reads

The boot build includes only the dependency closure of virtio_pci, virtio_blk and ext4 rather than copying the entire module tree. Kernel module compatibility and the smaller initramfs must be validated by the boot workflow. The guided menu is single-line text input, not a full-screen editor.

In the guest run `mbos workspace` for a guided menu; choose 0 to return to the shell. Create a data object, set its field, create a document, link the field and read the document using menu choices 2, 3, 4, 6, 7. No JSON is necessary. `mbos status` lists schema, actor, counts and journal head.

Create a verified backup with `mbos backup first`. Expected: MBOS BACKUP OK and /mnt/data/backups/first.db. Backups are on the same disk; copy the entire disk after a clean shutdown for independent protection. Verify a backup with `mbos-core /mnt/data/backups/first.db verify`. To recover without overwriting existing data, use a new destination: `mbos-core /mnt/data/backups/first.db replay /mnt/data/recovered.db`, then `mbos-core /mnt/data/recovered.db verify`. This does not switch the active workspace automatically.

Render and verify now use a single SQLite read snapshot. The rendered manifest head identifies the snapshot of the journal (not necessarily the baseline creation event). Files are static projections, not a live filesystem. Test with `cargo test --locked --all-targets` and `python3 boot/smoke.py`.

## ARM64 desktop (arm64-native)

`bash arm64/run.sh` stages the tree, builds and opens the desktop in a QEMU window at
1920×1080 by default. Pass `--res WIDTHxHEIGHT` to choose another mode. `--fresh` starts
from an empty data disk (`arm64/run-disk.img`); other options go to `cargo xtask run`.
After moving the MBOS checkout, a regular launch repairs the existing staging worktree
when its Git registration is available and keeps the data disk.
By hand: `stage=$(bash arm64/stage.sh); cd "$stage"; cargo xtask run` (add `--tcg` without Apple
Silicon; QEMU from Homebrew or MacPorts). Open **Documents** from the launcher: it starts
on the built-in guide, which explains creating, editing, organizing (rename, collections,
Trash, search), history and restore, import/export, backup and restore of all documents
(Back Up, Ctrl+B; Restore Backup…, Ctrl+Shift+B; files in `/data/home/Backups`) and
shortcuts. Start from a fresh data disk (`--disk new.img`) to see the whole guide. Details
and tests:
[arm64/README.md](../arm64/README.md).

**Details** (under the text in Documents) shows the revision on view: its type if it has
one, its fields (`name = value`), its links to other documents (`live`: follows the
target's current revision; `pinned`: a fixed revision) and, as things are now, the
documents that link to it (**Used by**, always as things are now). Double-click a link or a user, or select it
and press Enter, to go to that document (Documents switches to All or Trash if needed).
Picking an older revision in History shows that revision's fields and links. The guide
document "Collegamenti" has a field, a live and a pinned link to try this on. Details
shows only documents this app may read; a document with more than 256 links shows "Too
many links to show".

**Editing fields and links.** Under Details, type a field name (letters, digits, `-`, `_`;
Ctrl+K), pick its kind (Text, Number, Yes/No, Link (live), Link (pinned)), type the value
or pick the document to link to, and press **Set** (or Enter in Value); **Remove** removes
the field named on the left. Selecting a field or link in Details fills the editor with
it. Each Set or Remove is a new revision of the document, made on the revision you are
looking at with all its other fields kept. A pinned link points to the target's current
revision when you make it. If the document changed since that revision (another window,
or an older revision on view), nothing is saved and Documents offers to reload. A link to
a document that no longer exists, a wrong kind for the document's type, or more than 32
fields are refused with a message. Restoring a revision brings back its fields and links.

**Impact.** Details lists what a change to the selected document can affect now:
**Affects** names every document that links to it live, directly or through other live
links (with "direct" or "N steps"; a cycle counts each document once), or "Affects no
other documents". Documents that pin one of its revisions are listed apart as **Pinned
(not affected)**: a pinned link never follows later changes. Before Set, Remove, Apply
type, Restore this revision or Import as a new revision changes a document that affects
others, Documents names them and asks for a confirmation; the model service still checks
the change when it is saved. The confirmation is not bound to the journal head: a live
link added from another window after it is shown is not listed. Past 256 affected
documents the list says "more than 256". The Editor shows no impact and asks nothing when
it saves: it may only read the document it edits. Impact lists only documents this app
may read.

**Files.** Import (Ctrl+I) takes any file up to 1 MiB: UTF-8 text becomes a document as
before; any other file (a PDF, a picture) is kept exactly as it is, named after the file.
Documents does not open files: the preview gives its size, and Export (Ctrl+E) writes it
back byte for byte. To bring in a new version of a document or file, select it and press
Ctrl+Shift+I: the file becomes its next revision, with the same identity, its history and
links kept; a link pinned to an earlier revision still shows that revision. History
records "import:<file name>" as the source.

**Types.** A type says which fields its documents (entities) have. To make one, create a
document (say "Person"), name a field on the left of the field editor (`email`), choose
its kind, tick **Required** if every entity must have it, leave "Make this a type"
chosen and press **Apply type**. Details of a type lists its fields; Set and Remove then
change its definition, as a new revision. To make an entity, create a document, set its
fields, choose "Type: Person" and press Apply type: fields that do not fit (missing
required, wrong kind, unknown) are named and nothing changes. An entity keeps the type
revision it got; when the type changes Details says so, and Apply type again moves it,
with the same checks. A type cannot get ordinary fields and an entity cannot change to
another type. Search `email:rossi` finds documents whose field `email` contains "rossi" (and, like any search, documents whose text contains that phrase)
(numbers and links match exactly, yes/no as `yes` or `no`), as well as names and text.

**As of a date.** Type a UTC date and time in **As of** (Ctrl+T), as `2026-12-10 14:30`
or `2026-12-10 14:30:15`, and press Enter: Documents shows the selected document as it
was then, read-only: the revision current at the end of that minute (or second), its
text, fields and links, live links resolved to the revision their target had then, and
History selects that revision. Editing and Restore are off meanwhile. A time before the
first dated change is refused ("No dated history before …"), never shown as today's
state. Clear the field and press Enter, or pick a revision or another document, to go
back. Times come from the machine's clock (see "Who, when and why").

**Who, when and why.** Every change is stamped by the model service with the time (the
machine's clock, UTC), the user and where it came from (`desktop`, `editor`, `restore`,
`import:<file>`); History lists the date of each revision and Details starts with
"Changed <time> · <user> · <source>". Type a reason in **Reason (optional)** under
History (Ctrl+J) before a change made in Documents (restore, rename, move, Trash,
create, import): Details then shows "Reason …" for that revision. The Editor does not ask
for a reason. If the clock went backwards, the change is kept and marked "Clock anomaly";
revisions made before this version show "time not recorded". The time comes from the
machine's clock and can be set by its administrator: it says when, not who vouches for it.

### Try a complete Thread

```sh
bash arm64/run.sh --thread-demo
```

Open **Documents** from the desktop launcher. **Decisioni cucina** is selected on
startup. Click **Thread** or press **Ctrl+G**. The centre of the graph is the
selected document. On the left are its sources: **Planimetria cucina**, **Impresa
Rossi** and **Preventivo cucina**. On the right, **Budget cucina** uses the decision
directly and **Ordine lavori** uses it via the budget. **Verbale riunione** keeps
revision 2 of the decision. Solid arrows are live links. Dotted arrows show the
revision they pin. The quote is at revision 2, while the decision still points
to revision 1. Click any box to see its current revision and last change.

Back in Documents, **Details** shows the impact of changing **Decisioni cucina**.
**Budget cucina** is affected directly and **Ordine lavori** is affected in two
steps. **Verbale riunione** appears under **Pinned (not affected)**.

The demo is offline and uses synthetic documents saved to
`arm64/thread-demo-disk.img`. Changes persist across launches. Run
`bash arm64/run.sh --thread-demo --fresh` to discard demo changes and reload the
original example. On your usual disk, try Thread on the guide's **Collegamenti**.

### ARM64 channel backpressure

ARM64 channel writes are bounded by the existing 64-message queue and 4 MiB per-process
unread-message budget, plus a 64 KiB unread budget for each recipient endpoint. Payloads
and transferred handles count toward that endpoint budget. When the recipient queue cannot
accept a message, a write returns `SHOULD_WAIT` and the writer's `WRITABLE` signal clears;
draining or closing the receiving endpoint releases queued capacity. An empty endpoint
accepts any message the ABI allows (up to 64 KiB of data and 16 handles), so a valid message
is never refused outright; at most one such message exceeds the budget. Writers should wait
for `WRITABLE` after `SHOULD_WAIT`, or close the connection when its peer is no longer usable,
rather than retrying in a busy loop. The Model Service stops reading a client whose reply does
not fit until the client reads again; `Changed` notices that do not fit are dropped, so a
client that falls behind should re-read the objects it shows. A revoked client's channels are
refused but keep the client's service slots until it closes them. These
limits bound retained IPC memory; they do not replace service authorization or transaction
checks. See [ADR-0021](adr/0021-arm64-model-service.md) for the service boundary and remaining
acceptance requirements.

## Model-native documents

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

Expected: live prose says 60000 and approved says 50000; baseline prose contains 50000 in both positions. Rendered Markdown starts with the same live prose. Impact lists offer. Edit using `mbos edit-template offer 'New budget: {{cost:amount}}'`; references are regenerated atomically. Invalid or nonexistent references fail the entire write. Tokens are explicit top-level fields; repeated identical tokens share one reference. Existing ordinary documents are unchanged. New template documents use schema 4 but older binaries do not enforce template semantics: do not downgrade a workspace containing templates. This is a static file projection, not a mounted filesystem. No recursive text evaluation; strings are inserted verbatim. Host test: `cargo test --locked --test templates`. Guest test: `python3 boot/smoke.py`.

## Live ModelFS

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

Build prerequisites now include libfuse3-dev, fuse3 and pkg-config. `cargo test --locked --test model_files` validates the engine view; `python3 boot/smoke.py` additionally mounts the actual kernel FUSE filesystem, checks live updates, rejects direct writes and reboots.

## Local graphical Workspace

Download the boot artifact and extract all four files. On Ubuntu with QEMU and e2fsprogs installed:

```sh
sha256sum -c SHA256SUMS
MBOS_SECURE=0 bash run.sh
```

This is the legacy v0.3 workspace; plain `bash run.sh` boots the secure runtime page instead. Open http://127.0.0.1:8080 on the host. Copy the temporary token printed after MBOS WEB READY in the guest console into the login dialog. Create a Data object called budget with amount 50, then a Document called report. Enable template mode and insert a live reference to budget.amount. Save, change budget to 60, and refresh the report preview. Create a baseline, inspect history and impact, and verify the journal. Shut down via the guest console using `mbos shutdown`.

The interface is a dependency-free responsive HTML/CSS/JS prototype served by the Rust core. The model API accepts only explicit operations and expected revisions. The browser never accesses SQLite or chooses its actor. One local actor, ephemeral 256-bit token, same-origin checks, bounded HTTP requests, no CORS, no LAN binding. HTTP is unencrypted and intended only for a trusted local host. Do not forward the port or expose it to the LAN. This is not production authentication; multiuser identities, sessions, TLS, rate limiting and authorization policies are future gates. For offline boot use `MBOS_SECURE=0 MBOS_WEB=0 bash run.sh`; change the local port with MBOS_WEB_PORT=8081.

Host API test: `cargo test --locked --test web`. Guest end-to-end API test: `python3 boot/web_smoke.py` after building the image. Expected markers MBOS WEB GUEST SEMANTIC PASS (semantic context, reviewed import, live render, impact, trace, agent token denied writes) and MBOS WEB GUEST PASS. Host test of the agent token: `cargo test --locked --test web agent_token_is_read_and_preview_only`. Existing ModelFS and boot regression tests remain mandatory.

## Browser acceptance and portability

The Model API now lives in src/model_api.rs, independent of the HTTP transport, but still relies on Store/SQLite. Actor is supplied by the trusted caller, never the JSON request. Host test: `cargo test --locked --test model_api`. Browser test (Linux, Python 3 and Chromium prerequisites):

```sh
cargo build --locked
python3 -m venv /tmp/mbos-browser
/tmp/mbos-browser/bin/pip install playwright==1.51.0
/tmp/mbos-browser/bin/python -m playwright install --with-deps chromium
/tmp/mbos-browser/bin/python workspace/browser_test.py
```

Expected MBOS BROWSER PASS: login, create and edit data, insert a document reference, save, update source, observe new resolved text, mobile-width layout and verify journal. LAN remains disabled. Independent kernel design and staged acceptance gates are in [ADR-0009](adr/0009-kernel-independence.md).

## Ontology engine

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
has a JSON editor, not a visual ontology designer. Browser runner
pinned to Ubuntu 24.04 after Playwright failed on ubuntu-latest (26.04).

## Semantic import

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

## Semantic operating environment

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

Not implemented: general ontology reasoner, durable revalidation workflow,
ontology package composition, source-format fidelity. Status: [ROADMAP](ROADMAP.md).

## AI providers — Codex, Claude Code and Ollama

See [AI integration](AI_INTEGRATION.md) for local MCP setup, read/preview tools, explicit provider proposal exchange and data-sharing boundaries. Tests: `python3 tools/test_mbos_mcp.py` and `python3 tools/test_semantic_planner.py`. Live clients are not yet verified.

## Semantic acceptance tests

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
No live Codex/Claude calls or external charges are part of CI. Status and
remaining gates: [ROADMAP](ROADMAP.md).

## Secure runtime (Linux, isolated test VM only)

```sh
cargo build --locked
sudo python3 tools/runtime_acceptance.py
```

Expected: MBOS RUNTIME UID + ISOLATION + REVOCATION PASS and MBOS SEMANTIC PROJECTION + SERVICE LIFECYCLE PASS, MBOS ASC-08 PASS and MBOS SEMANTIC PROJECTION + SERVICE LIFECYCLE PASS.

ASC-08 (self-modelling OS), root only: a service may name a configuration object (`"config":"C"`) whose payload sets its worker limits (`memory_mib`, `cpu_seconds`). C changes only through `service-config-preview` (services using C, their dependents and documents citing C, plus head and approval) followed by `service-config-put` with that head and approval. Observed state is recorded in the journal as `runtime-observed-<service>` when it changes; `service-observe` reads it from there. A worker counts as running only if it answers a health probe. A failed start is not retried until the definition or its configuration changes, or `service-reconcile` requests a retry. The test injects a real failure (`memory_mib: 1`), checks there is no restart loop, fixes C, and checks service D recorded no change. The fixture copies the binary to a root-owned temporary directory; the runtime rejects untrusted executable ancestry. See ADR-0014 for the restricted document and fixed-worker service contract. The test uses a
fresh temporary private DB, separate Linux UIDs, denial of direct database
reads, spoofed actor rejection, stale write denial, policy revocation and
restart. It requires root inside a disposable Linux VM or CI runner.
No changes to system users or persistent services.

See [ADR-0013](adr/0013-local-reference-monitor.md). This is separate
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

## Secure guest profile

```sh
MBOS_WEB=0 bash boot/run.sh      # secure is the default profile
```

Expected console marker: MBOS SECURE BOOT OK. With `MBOS_WEB=0`: no network interface or legacy
web service. The console is a trusted root administrator, not an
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

## Sandboxed document parser (secure profile)

Any authenticated client can ask the broker to extract text from a TXT, MD, DOCX or XLSX file
(at most 1 MiB, base64 in `content`). The broker runs the parser in a new process per document
under UID 61950 with a seccomp filter that allows only reading the input, writing the result,
non-executable memory and exit; 256 MiB of memory, 5 s of CPU, at most 2 parsers at a time.

```sh
mbos runtime '{"op":"document-extract","name":"report.docx","content":"<base64>"}'
```

Expected: `text` in the same format as `tools/document_extract.py`, plus `sha256`, `media_type`,
`extractor: mbos-sandbox-v1` and `sandbox_uid: 61950`. Refused: other types (PDF included),
entity declarations, archives whose declared expanded size exceeds 32 MiB, malformed archives.
Host check without the sandbox: `mbos extract FILE`. Tests: `cargo test --lib extract`,
`python3 tools/test_document_extract.py` (Rust and Python give identical text), `sudo python3
tools/runtime_acceptance.py` (`MBOS PARSER SANDBOX PASS`), `python3 boot/secure_smoke.py`
(`MBOS SECURE PARSER SANDBOX PASS`). Service and application UIDs are limited to 61000–61899;
61900–61999 are reserved for system principals.

## Host resources through the broker (files, devices, TCP)

The administrator declares host resources in `runtime-policy` next to the grants:

```json
{"grants":[{"uid":61010,"id":"file:notes","op":"read"},{"uid":61010,"id":"tcp:api","op":"write"}],
 "resources":{"file:notes":{"path":"/mnt/data/files/notes.txt"},
              "device:random":{"path":"/dev/urandom"},
              "tcp:api":{"address":"10.0.2.2:8081"}}}
```

A local process asks `{"op":"resource-open","id":"file:notes","mode":"read"}` on the broker
socket. If its UID holds the grant (`read` or `write`; TCP needs `write`), the broker records
`{uid, resource, mode}` in the journal object `runtime-resource-access` and returns the response
line with an already-open descriptor attached (`SCM_RIGHTS`; in Python `socket.recv_fds`). Files
and devices are opened without following a final symlink, under root-owned ancestors, and must
be a regular file or a character device; read grants give read-only descriptors. Keep governed
files root-only (mode 0600 in a 0700 directory) so the broker is the only way in. Limits: a
handed-over descriptor cannot be revoked (stop the process instead); denied requests are not
journaled; the web gateway refuses `resource-open`; processes MBOS did not start can still open
their own network sockets (processes it starts cannot: seccomp). Test: `sudo python3
tools/runtime_acceptance.py` (`MBOS RESOURCE HANDLES PASS`, and the hostile suite).

## Runtime web gateway (secure profile, browser)

The secure profile can expose a web page for the runtime. The gateway is an ordinary broker
client running as UID 61900: it never opens the database and sees only what `runtime-policy`
grants to `uid:61900`.

```sh
bash boot/run.sh      # the default; optional MBOS_WEB_PORT, default 8080
```

Open https://127.0.0.1:8080 on the host. The certificate is self-signed, generated in the guest
on first boot and kept on the data disk (`/mnt/data/secure-tls`): before accepting the browser
warning, compare the certificate's SHA-256 fingerprint (in the browser's certificate viewer)
with the `MBOS WEB TLS SHA256` line on the console. It stays the same across reboots, so the
check is needed once. To use your own certificate, put `cert.pem` and `key.pem` (mode 0600) in
that directory before booting; the gateway reads them as root, then drops to UID 61900. Then log
in, or paste the token printed after `MBOS WEB READY` on the console. Until the administrator grants something, the page shows only the gateway's
identity. On the console, grant what the browser may see (read the current generation with
`mbos runtime '{"op":"policy"}'` and pass it as `expected`):

```sh
mbos runtime '{"op":"policy-replace","expected":1,"policy":{"grants":[
  {"uid":61900,"id":"runtime-services","op":"read"},
  {"uid":61900,"id":"budget","op":"read"},{"uid":61900,"id":"budget","op":"propose"}]}}'
```

`runtime-services` + `read` allows observing services (desired and observed state from the
journal) and nothing else. The page shows services (refreshed every 2 s), the gateway's
capabilities, readable objects and documents with their history (values for data, revision/author/time
only for documents), submits proposals and shows their status (pending, stale, committed); approval stays on the
console (`proposal-review`, `proposal-approve`). Single principal for everyone using the page: no per-user sessions, no TLS, no
LAN (v0.4.x).

### Web users and sessions

Each person gets their own broker principal instead of sharing the gateway's. On the console:

```sh
mbos runtime '{"op":"user-create","user":"alice","uid":62001}'   # prints a one-time invite code
```

UIDs 62000–62999 are reserved for web users. Give alice the invite code. On the page she opens
"First access with an invite code", enters it and chooses a password (at least 12 characters);
afterwards she logs in with user name and password. Grant her objects exactly as for any UID
(`{"uid":62001,"id":"budget","op":"read"}`); the journal records her writes and proposals as
`uid:62001`. Sessions end after 30 minutes without requests, after 8 hours, on logout, or when
the administrator runs `user-disable` (blocks the user) or `user-reset` (new invite, password
cleared). `user-list` shows users and open sessions; `runtime-session-log` (readable with
`model-admin` `history`) records enrollments, logins, logouts, expiries and revocations, never
tokens. A broker restart logs everyone out.

Failed logins are limited: 10 failures for one account, or 20 from one address, within 15
minutes lock logins for that account or address until 15 minutes after the first failure
(existing sessions keep working). Failures of existing accounts and every lock are journaled in
`runtime-session-log`. In the VM every host connection comes from the same QEMU address, so the
address limit applies to all host browsers together; `mbos runtime '{"op":"login-unblock"}'`
clears all locks. While a page is open it polls every 2 s, which keeps the session alive.

### Opening the gateway to the local network

By default the port is reachable only from the host itself. To let other computers on the LAN
use it:

```sh
MBOS_LAN=1 MBOS_LAN_HOST=192.168.1.20 bash boot/run.sh   # the host's address or name on the LAN
```

`run.sh` refuses unless the profile is secure with the web gateway on and `MBOS_LAN_HOST` is set.
On the network the gateway serves HTTPS only, accepts only that host name, and the console token
is disabled: everyone logs in with a user account. The certificate generated on first boot names
`MBOS_LAN_HOST`; if the disk already has a certificate from an earlier boot, delete
`/mnt/data/secure-tls` in the guest (or use a new disk) to generate one with the new name, and
compare the fingerprint again. Check your host firewall: anyone who can reach the port can try
to log in (login limits apply, and in this mode each LAN address is limited separately).

### Approvals by more than one person

By default only the administrator console approves proposals. To require, for example, two of
alice, bob and the local UID 61001 for changes to `contract`, add `approvals` to the policy:

```sh
mbos runtime '{"op":"policy-replace","expected":7,"policy":{"grants":[...],
  "approvals":{"contract":{"required":2,"approvers":[62001,62002,61001]}}}}'
```

Approvers need a `read` grant on the object. They see the proposals waiting for them in "To
approve" on the page (or `proposal-pending`) and approve with `proposal-approve`. The proposer
cannot approve their own proposal, each approver counts once, and root approves only if listed.
When enough approvals are recorded the broker commits the change (journal actor
`runtime-admin`); who approved is in `runtime-approval-HASH`. Any change to the object or to the
policy makes the proposal stale, including approvals already given. The administrator can still
change the object directly or rewrite the policy: approvals constrain proposals, not root.

Tests: host `cargo test --locked --test web gateway_only_forwards_to_the_broker`; Linux
`sudo python3 tools/runtime_acceptance.py` (marker `MBOS RUNTIME WEB GATEWAY PASS`); guest
`python3 boot/secure_smoke.py` (marker `MBOS SECURE WEB GATEWAY PASS`).

## Local secure graphical Workspace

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
- [Manifesto](MANIFESTO.md)
- [Architecture](ARCHITECTURE.md)
- [Metamodel](METAMODEL.md)
- [Requirements](REQUIREMENTS.md)
- [Use cases](USE_CASES.md)
- [ASOT Challenge Suite — 10 comparative acceptance scenarios, including AI semantic document import](ASOT_CHALLENGE_SUITE.md)
- [Roadmap](ROADMAP.md)
- [Security](SECURITY.md)
- [Prior art](PRIOR_ART.md)
- [Host-first decision](adr/0001-host-first.md)
- [Licensing](LICENSING.md)
- [Contributing](../CONTRIBUTING.md)

MBOS does not claim SysML conformance or novelty of its individual mechanisms. Its research hypothesis is that integrating them into an operating environment yields measurable benefits.

## Quick start — host CLI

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

Expected: build exits 0; the integration suite passes (document thread, validation, replay and interrupted transaction; crash_worker is a subprocess helper); lint exits 0 if no warnings. See [CI runs](https://github.com/timetravel0/MBOS/actions).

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

Expected: the first command exits nonzero with `not the authority`; `authority` returns `"local"`; `transfer` returns revision 4; the next `put` as `local` exits nonzero; the `put` as `finance` returns revision 5. Identity is declared, not authenticated ([ADR-0004](adr/0004-object-authority.md)).

### 4c. Integrity (hash-chained journal)

```sh
cargo run -- "$DB" verify
cargo run -- "$DB" head
cargo run -- "$DB" history budget
```

Expected: `verify` returns `{"head": "<64 hex>", "records": N}` and exits 0; `head` returns the same digest; each history record has `ts`, `prev` and `digest`, and each `prev` equals the previous record's `digest`. Any edit to the journal or the projections makes `verify` exit nonzero (`digest mismatch`, `chain broken` or `projections differ`). Store `head` elsewhere to detect a complete rewrite ([ADR-0005](adr/0005-journal-integrity.md)).

### 4d. File view (models as files)

```sh
cargo run -- "$DB" render "$DEMO_DIR/view"
cargo run -- "$DB" render "$DEMO_DIR/view-approved" approved
cat "$DEMO_DIR/view/report.md" "$DEMO_DIR/view-approved/report.md"
cat "$DEMO_DIR/view/.mbos-manifest.json"
```

Expected: each `render` returns `{"dir": ..., "files": 3, "head": ...}`. `view/report.md` contains ``- `budget.value` = 70000 (revision 5)`` (after section 4b); `view-approved/report.md` contains ``= 60000 (revision 2)``. The manifest lists `budget.json`, `contract.md` and `report.md` with revision, authority and digest. Rendering into an existing directory exits nonzero. The view is read-only and a snapshot ([ADR-0006](adr/0006-file-projection.md)).

### 5. Record verification

Record the output of `git rev-parse HEAD`, `rustc --version`, `cargo --version`, host OS, command exit codes and test output in the relevant [GitHub issue](https://github.com/timetravel0/MBOS/issues). Redact private paths and secrets. A failed check means the related [ROADMAP](ROADMAP.md) criterion stays Open.

Databases created before schema 2 (branch `asot-core`) are refused; recreate them. See [CHANGELOG](../CHANGELOG.md).

Object IDs are limited to `A-Z a-z 0-9 . _ -` (max 128, not starting with `.`).

Known limitations: [Security](SECURITY.md); missing work: [ROADMAP](ROADMAP.md).

## Identity (ADR-0018)

Every journal record names its real author in `actor`. In the secure profile this is the Linux UID authenticated by the broker (`uid:N`, root = `runtime-admin`). Writes by non-owners require a `write` grant in `runtime-policy`, and `verify`/`replay` re-check them against the policy in force at that point. Check with `cargo test --test thread policy_` and, on Linux as root, `sudo python3 tools/runtime_acceptance.py` (expects the history of `project` to show actor `uid:61001`). The development profile (CLI, web, ModelFS) uses declared identities and is not a security boundary.

## Common development tasks

`cargo xtask help` lists tasks. `cargo xtask build` builds the existing Linux boot bundle; `cargo xtask run` boots the secure offline profile after build. `cargo xtask check` runs Rust tests and Clippy; `cargo xtask boot-test` runs the three existing guest smoke suites. These shortcuts do not replace the complete CI acceptance matrix. See prerequisites above.

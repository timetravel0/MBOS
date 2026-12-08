# Information as model objects in the applications (ARM64): project design

Status: approved by the owner on 2026-12-08 with decisions D1–D5 below.
Each step is implemented only after its detailed plan is written and agreed.
ROADMAP remains the only place for verified status.

## Intent

The owner wants to treat information, files, documents and entities as
model objects in the authoritative source of truth (ASOT): each has a stable
identity, immutable history, typed properties and typed links, and the user
works with them through the desktop applications, not through tests or IPC
probes. Today on ARM64 the model core can do much of this, but no application
exposes it.

## Reference use case: a kitchen renovation

Agreed with the owner as the first real-world use case; further use cases
will be added later. Over three months a user collects a contractor's quote
(PDF), a floor plan (photo), site-visit notes, two contractors with contact
details and a decisions document. The quote is revised twice. Six months
later there is a dispute: what exactly was agreed, and when?

| # | User action | Today | Covered by |
|---|---|---|---|
| 1 | Import quote PDF and floor-plan photo | Refused: UTF-8 text ≤ 1 MiB only | Step 7 |
| 2 | Create contractor "Mario Rossi" with phone/email | Plain text only; no schema IPC | Step 6 |
| 3 | Decisions links accepted quote (pinned) and contractor (live) | Core only, no UI | Steps 1, 3 |
| 4 | Revised quote imported as new revision of the same quote | Import always creates a new object | Step 7 |
| 5 | What refers to this quote? | Trace IPC, no UI | Step 1 |
| 6 | Budget changes: what is affected? | Impact IPC, no UI, unbounded traversal work | Step 4 |
| 7 | Find everything about Mario Rossi | Name and current text only | Step 6 |
| 8 | What did the decision say on 12 March? | Core replay only; revisions carry no time | Steps 2, 5 |
| 9 | Who changed the quote link and why? | Principal only; no reason/time/source | Step 2 |
| 10 | Share decisions read-only with a partner | Principal-wide grants; one desktop user | Later (P0 ACL, users) |
| 11 | Back everything up | Works (A6) | none |

The final acceptance of the project is this use case driven end to end in
the emulator (rows 1–9 and 11), with screenshots, reboot and power cut.

## Where the project starts (2026-12-08, commit b2c16a8)

- Documents (`arm64/mbos/user/objects`, ~1,100 lines) lists, searches,
  organizes, shows history, restores, imports/exports UTF-8 text, backs up.
  It holds a broad read/write channel. The Editor receives a channel scoped
  to one object (R2).
- `modeld` already serves, through one `may()` check: `ReadProperties`,
  `WriteProperties` (broad writers only, previewed before commit), `Trace`
  (outgoing/incoming, hidden endpoints filtered), `Impact` (live, transitive,
  visible-only), `PreviewText`. The client library wraps all of them.
  Nothing in the desktop calls them.
- Core supports schemas and pinned schema bindings (M3, journal tags 5/6),
  but no IPC request creates or binds a schema.
- Documents are UTF-8 text up to 1 MiB; journal ≤ 64 MiB. Ordinary files
  live in the vibeOS filesystem (`/data`), outside the journal.
- Known limits that matter here: `Impact`/`Trace` results are bounded but
  traversal allocations are not bounded independently of store size (R1
  residual, P1); property-only revisions clone their property map (H2a);
  H3 independent review deferred by owner; durable per-object ACL is P0
  and not started.
- Authorization today is principal-wide: a broad channel (Documents) can
  read every object, so "hidden" objects exist only for scoped/delegated
  channels. Open apps are not reconnected after modeld restarts (A6
  residual); the user reopens them.

## Goals

1. A user can see and change an object's properties and links, and see who
   depends on it, from the desktop.
2. A user can see the impact of a change before committing it.
3. A user can create typed entities from schemas and keep them valid.
4. Ordinary files (including binary content) can become model objects with
   the same identity, history and links.

## Non-goals

- No business-domain application (PLM, finance, project management); those
  remain semantic test fixtures.
- No ontology features beyond M3 (D2) and no file viewers (D3).
- No second store or database; the journal stays the only authority.
- No AI proposals in this project.
- No change to the Linux profile.

## Anti-goals (a failure even if it works)

- Any application gains a write path that bypasses `modeld`/`may()`.
- A panel reveals names, IDs, counts or paths of objects the user cannot read.
- Pinned links shown or propagated as if they were live.
- History shown as "traceability" without the link data behind it.
- A step declared done without emulator screenshots inspected and CI green.

## Approaches considered (for where the model UI lives)

- **A. Details panel inside Documents (recommended).** Documents already
  has the broad channel that trace/impact need; no new component or trust
  decision.
- B. Separate Inspector app launched by Documents. Needs a broad read channel
  for a second app (new trust decision); scoped channels cannot trace,
  because tracing would reveal other objects.
- C. Inside the Editor. Same access problem as B and mixes text editing with
  graph editing.

Owner choice: A.

## Increments

Every step: positive, negative, recovery and regression evidence; host
tests; `model-test.py` guest checks where `modeld` changes; `xtask e2e`
`mbos` checks driven with the mouse with real screenshots inspected; replay
of the resulting journal matches; footprint and latency measured (advisory);
USAGE and the built-in guide updated; ROADMAP entry with run numbers only
after CI is green. Each step is planned in detail (writing-plans) only when
the previous one is accepted.

### Step 0: decisions on record (docs only)

- AGENTS.md and ROADMAP: owner lifts the stabilization freeze entirely
  (D4); P0 items (durable ACL, mandatory governance) and the H3 review stay
  open and are listed as residual risks.
- OS_SCENARIOS: add OS17 "Work with typed information" (see, link, type and
  change objects; see dependants and impact; deny hidden objects) and extend
  OS12 with "a file becomes a model object" for step 7.
- Done when: docs committed, nothing else changes.

### Step 1: Details panel, read-only (OS15, OS17)

- User sees, for the selected document and shown revision: its fields
  (name = value, typed), its links out (target name, live/pinned, resolved
  revision), its links in ("Used by": source name, field, live/pinned), and
  its schema binding if any. Clicking a link selects that object.
- Viewing an older revision shows that revision's fields and links (trace
  of that exact source revision).
- Uses only existing requests (`ReadProperties`, `Trace`). No `modeld`,
  journal or client-library change.
- Empty states: "No fields", "No links", "Not used by other documents".
- Refreshes when a change notice for the object or a linked object arrives.
- Negative: `Exhausted` is shown as "Too many links to show", not a
  partial list. Hidden endpoints: with principal-wide grants Documents can
  read every object, so the UI cannot be shown a hidden target; the
  existing guest tests for scoped channels (R1/R2) remain the evidence, and
  a UI-level hidden-target test waits for the durable ACL (P0). Recorded as
  residual risk, builder call (owner may override).
- Fixture: the built-in guide declares fields and links (trailing `@field`
  / `@link` lines, loaded by modeld on the first start as ordinary
  `Properties` records by SYSTEM), so a fresh system shows a linked example
  and the graphical e2e has links without a test client (the desktop e2e
  has no model test client). No IPC or journal format change.
- Done when: e2e opens Documents, selects a linked document, screenshots
  fields/links/used-by, follows a link, shows an older revision's links,
  survives reboot; hidden-target negative passes.

### Step 2: time and provenance on every revision (OS15, T04)

Comes before any step that lets users create links or types, so that every
semantic change made by users is dated and attributable.

- New ADR (journal format, trust): each new record carries the commit time
  from the kernel wall clock (`drivers/rtc.rs`), stamped by modeld, never
  supplied by a client; an optional reason (bounded text) and source
  (`desktop`, `import:<file name>`, `restore`, `backup-restore`). Times are
  compared with the previous dated record at commit; a time earlier than
  it is committed with an explicit clock-anomaly mark (D5), shown in
  history, never refused, reordered or replaced by an invented time. Replay
  verifies the mark is present exactly when the time goes backwards.
- Legacy records keep no time: shown as "time not recorded", never invented.
- Trust statement: the RTC is the host clock under QEMU and settable by a
  local administrator on hardware; it is attributable time, not a signed
  timestamp.
- Documents history shows who, when, source and reason; the save in
  Documents and the Editor asks for an optional reason.
- Negative: client-supplied time impossible by protocol; malformed times
  and a backwards time without its anomaly mark refused on replay; mixed legacy/new journal replays.
- Recovery: power cut after commit → time and reason preserved.
- Done when: e2e saves with a reason, history shows time/actor/reason,
  reboot keeps it; replay matches; old journals still open.

### Step 3: edit fields and links (OS17, OS04)

- Add/change/remove a field of kind text, integer, true/false, or link.
  A link is chosen from a document picker (only readable documents) with a
  live/pinned choice; pinned uses the shown revision of the target.
- Save sends `WriteProperties` with the shown revision as precondition.
  Stale revision → conflict dialog offering reload; dangling target →
  refused with message; read-only principal → edit controls disabled and
  the service still refuses (both tested).
- Bound to a schema: required fields and kinds from the pinned schema are
  enforced in the form; the service remains the authority.
- Restore of a revision restores its fields and links (existing behavior),
  shown in the panel.
- Recovery: modeld killed during a save → Documents reports the store
  unavailable (apps are not reconnected today); reopened, it shows either
  the old or the new revision, never a partial map; power cut after
  acknowledgement → link present after boot.
- `WriteProperties` replaces the whole map: the form always starts from the
  full map read at the shown revision, so untouched fields are kept; the
  revision precondition refuses a map read from an older revision.
- Done when: e2e creates a link with the mouse, edits a field, hits a stale
  conflict from a second window, reboots and sees everything; replay matches.

### Step 4: impact before saving (OS16)

- Prerequisite (P1 hardening): bound `Trace`/`Impact` traversal work and
  allocations independently of store size; `Exhausted` instead of unbounded
  growth. Host tests with a large synthetic graph.
- Documents shows "Affects N documents" with the list (name, distance) for
  the selected object, live links only; pinned dependants listed separately
  as "Pinned (not affected)".
- Before saving a field/link change in Documents: a confirmation showing
  direct and transitive potential impact; the save is still checked again by
  the service.
- Editor: shows no impact. Its scoped channel cannot read other objects,
  and the contract (T03) forbids revealing hidden IDs or counts, so even a
  count without names is excluded. Impact is reviewed in Documents.
- Done when: e2e shows a diamond and a cycle impact list, a pinned dependant
  not counted, confirmation before save; hidden dependant not shown.

### Step 5: view the past at a date (OS15, T02)

- Documents gains "View as of…": the user picks a date and time; modeld
  finds the last journal head at or before it and serves a read-only
  snapshot (`replay_at`), with the same `may()` filtering; names, text,
  fields and links as they were. Every view says "as of <time>, read-only".
- A date before the first dated record is refused clearly ("no dated
  history before …"), never mapped to the latest state.
- New IPC request bounded in time and memory (replay of a prefix); ADR
  amendment for the cost and for which grant may ask.
- Done when: e2e changes the decisions document, views it at the earlier
  time and sees the old text and old pinned link; reboot; replay matches.

### Step 6: types (schemas and typed entities) (OS17)

- New ADR (trust boundary): who may define/bind schemas (separate grant or
  any broad writer), IPC requests for `DefineSchema`/`BindSchema`, limits.
- Documents: "New ▸ type…" creates a schema object from a form (field name,
  kind, required); "New ▸ <type>" creates an entity with a form generated
  from the schema's pinned revision; "Change type revision" migrates
  explicitly and shows which fields fail.
- Constraint scope: current M3 subset only (D2).
- Negative: incompatible migration refused without mutation; schema object
  cannot get fields; restore across type identity refused (already core-
  tested, now through the UI).
- Search by field and by link: "email contains rossi", "links to <object>"
  (readable objects only, bounded results).
- Done when: e2e defines "Person" with required "email", creates two
  people, links a document to one, finds it by field, evolves the schema,
  migrates one entity, reboots; replay matches.

### Step 7: files as model objects (OS12, OS17)

- New ADR (journal format, limits, memory): binary content in the journal
  (new record kind, parts like `Append`), maximum size per object and total,
  memory of the projection (content must not be cloned per revision).
- Documents imports any file from `/data` as an object with a content type;
  exports it back; text files keep working as today.
- Import as a new revision of an existing object (quote v2 replaces v1,
  same identity, pins to v1 unchanged), source recorded (step 2).
- Binary objects are stored and exported only; the desktop does not open them (D3).
- Recovery: power cut during a large import → either absent or complete;
  journal limit reached → clear refusal.
- Done when: e2e imports a binary file, links it from a document, exports
  it byte-identical, reboots; power-cut matrix passes.

### Later (not in this project unless decided)

Governed approval for field/link changes (extending R4); durable per-object
ACL (P0) and real desktop users (use case row 10); history of links across
time ranges; AI proposals (OS13).

## Owner decisions (2026-12-08)

- D1. The UI lives in a Details panel inside Documents (approach A).
- D2. Step 6 supports only what M3 supports today: versioned schemas,
  required fields, known names, exact scalar/reference kinds, pinned
  bindings, explicit migration. No link target types, cardinality or
  inheritance.
- D3. Step 7 stores and exports binary files only; the desktop does not
  open them (no viewers).
- D4. The stabilization freeze is lifted entirely (step 0 updates AGENTS.md
  and ROADMAP); P0 items and the H3 review remain recorded open risks.
- D5. A clock that moves backwards does not stop commits: the record keeps
  its actual time and is marked as a clock anomaly, visible in history; it
  is never reordered or given an invented time.

## Left to the builder

Widget layout details within vibe-app conventions, message wording,
fixture contents, test names, and order of work inside a step.

# Information as model objects in the applications (ARM64): project design

Status: draft for owner approval. No implementation before approval of this
document and of each step's definition below. ROADMAP remains the only place
for verified status.

## Intent

The owner wants to treat information, files, documents and entities as
model objects in the authoritative source of truth (ASOT): each has a stable
identity, immutable history, typed properties and typed links, and the user
works with them through the desktop applications, not through tests or IPC
probes. Today on ARM64 the model core can do much of this, but no application
exposes it.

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
- No general ontology editor with inheritance/cardinality in this project
  unless the owner decides otherwise in step 4.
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

Owner choice: pending (see Open decisions, D1).

## Increments

Every step: positive, negative, recovery and regression evidence; host
tests; `model-test.py` guest checks where `modeld` changes; `xtask e2e`
`mbos` checks driven with the mouse with real screenshots inspected; replay
of the resulting journal matches; footprint and latency measured (advisory);
USAGE and the built-in guide updated; ROADMAP entry with run numbers only
after CI is green. Each step is planned in detail (writing-plans) only when
the previous one is accepted.

### Step 0: decisions on record (docs only)

- ROADMAP: owner lifts the freeze for this project only; P0 items (durable
  ACL, mandatory governance) and the H3 review stay open and are listed as
  residual risks.
- OS_SCENARIOS: add OS17 "Work with typed information" (see, link, type and
  change objects; see dependants and impact; deny hidden objects) and extend
  OS12 with "a file becomes a model object" for step 5.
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
- Fixture: the e2e creates linked documents through the existing guest
  test client; the built-in guide is unchanged in step 1 (guide examples
  are loaded by modeld and need link metadata; they move to step 2).
- Done when: e2e opens Documents, selects a linked document, screenshots
  fields/links/used-by, follows a link, shows an older revision's links,
  survives reboot; hidden-target negative passes.

### Step 2: edit fields and links (OS17, OS04)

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
- Built-in guide: modeld's guide loader gains link metadata so a fresh
  system shows a small linked example (guide document about links).
- Done when: e2e creates a link with the mouse, edits a field, hits a stale
  conflict from a second window, reboots and sees everything; replay matches.

### Step 3: impact before saving (OS16)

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

### Step 4: types (schemas and typed entities) (OS17)

- New ADR (trust boundary): who may define/bind schemas (separate grant or
  any broad writer), IPC requests for `DefineSchema`/`BindSchema`, limits.
- Documents: "New ▸ type…" creates a schema object from a form (field name,
  kind, required); "New ▸ <type>" creates an entity with a form generated
  from the schema's pinned revision; "Change type revision" migrates
  explicitly and shows which fields fail.
- Constraint scope: decision D2 (current M3 subset only, or add link target
  type and cardinality).
- Negative: incompatible migration refused without mutation; schema object
  cannot get fields; restore across type identity refused (already core-
  tested, now through the UI).
- Done when: e2e defines "Person" with required "email", creates two
  people, links a document to one, evolves the schema, migrates one entity,
  reboots; replay matches.

### Step 5: files as model objects (OS12, OS17)

- New ADR (journal format, limits, memory): binary content in the journal
  (new record kind, parts like `Append`), maximum size per object and total,
  memory of the projection (content must not be cloned per revision).
- Documents imports any file from `/data` as an object with a content type;
  exports it back; text files keep working as today.
- Which binary types the desktop can open: decision D3.
- Recovery: power cut during a large import → either absent or complete;
  journal limit reached → clear refusal.
- Done when: e2e imports a binary file, links it from a document, exports
  it byte-identical, reboots; power-cut matrix passes.

### Later (not in this project unless decided)

Governed approval for field/link changes (extending R4); durable per-object
ACL (P0); history of links across time ranges; AI proposals (OS13).

## Open decisions for the owner

- D1. Where the UI lives: A (Documents panel), B (Inspector app), C (Editor).
- D2. Step 4 constraint scope: M3 subset only, or also link target type and
  cardinality, or also inheritance.
- D3. Step 5 binary types: store and export only, or also open images
  (and which others).
- D4. Freeze: lifted for this project only (recommended) or entirely.

## Left to the builder

Widget layout details within vibe-app conventions, message wording,
fixture contents, test names, and order of work inside a step.

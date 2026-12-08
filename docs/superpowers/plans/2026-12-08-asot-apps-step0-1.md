# Steps 0–1: decisions on record and the Details panel — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record the owner's decisions (freeze lifted, OS17), then let a Documents user see a document's fields, its links and who uses it, on a fresh system that already contains linked guide documents.

**Architecture:** No new IPC request, no journal format change. The built-in guide (loaded once by `modeld` from the read-only image) gains declared fields and links, committed as ordinary `Change::Properties` records by `SYSTEM`. Documents adds a Details list fed by the existing `Client::properties` and `Client::trace` calls; activating a link row selects the target.

**Tech Stack:** Rust (no_std guest apps on vibeOS, `vibe_ui`), `mbos-model` host tests, `arm64/model-test.py` (QEMU guest acceptance), `cargo xtask e2e --only mbos` (graphical acceptance with screenshots).

**Spec:** `docs/superpowers/specs/2026-12-08-asot-applications-design.md` (steps 0 and 1).

## Global Constraints

- No new `Request`/`Reply` tag, no new journal record tag, no change to `may()` or grants.
- Every read goes through `modeld`; Documents never reads `/.model`.
- Guide metadata is trusted only because the guide is in the read-only system image; it is still validated by the same `Store::check` as any commit.
- Hidden endpoints: Documents holds a broad channel (principal-wide grants), so it cannot be shown a hidden target; evidence for hidden endpoints remains the existing scoped-channel guest tests. Record as residual (spec step 1).
- Evidence rules (AGENTS.md): real emulator screenshots inspected, serial logs retained, CI green before any ROADMAP claim; USAGE updated for behavior changes.
- Build/test from the staged tree: `stage=$(bash arm64/stage.sh)`; host tests `(cd "$stage" && cargo test --locked -p mbos-model --lib)`.

## Review Focus

1. A guide file with a malformed `@` line: the document is still added with its text, metadata dropped and logged; first start never aborts the rest of the guide. → Task 2 test `guide_metadata_errors_do_not_lose_text`, Task 3 behavior.
2. An `@` line inside the body (not trailing) is ordinary text, not metadata. → Task 2 test `at_sign_inside_body_is_text`.
3. A link row whose target is in the Trash or another collection: activating it must still select it (switch place). → Task 4 e2e step.
4. `Trace` answering `Exhausted` (more than 256 edges): the panel shows "Too many links to show", never a partial list. → Task 4 code path; no fixture can reach 257 edges in the e2e — recorded as untested in the ROADMAP entry.
5. Viewing an older revision: fields and outgoing links come from that exact revision; "Used by" is labelled as current. → Task 4 (serial line includes the revision); different links per revision can only be produced once editing exists (step 3), recorded.

---

### Task 1: Step 0 — owner decisions on record (docs only)

**Files:**
- Modify: `AGENTS.md` (section "Stabilization freeze (owner decision)")
- Modify: `docs/ROADMAP.md` (append one entry)
- Modify: `docs/OS_SCENARIOS.md` (add OS17, extend OS12)

- [ ] **Step 1:** Replace the AGENTS.md freeze section with "Freeze lifted (owner decision, 2026-12-08)": functionality may grow again following `docs/superpowers/specs/2026-12-08-asot-applications-design.md`; integrity, authorization, recovery and resource-bound defects still take priority over features; P0 (durable ACL, mandatory governance) and the H3 independent review remain open risks. Keep every other rule.
- [ ] **Step 2:** Append to ROADMAP: owner lifted the freeze entirely; project "information as model objects in the applications" approved with D1–D5 (link the spec); P0 items and H3 review remain open residual risks; no implementation evidence yet.
- [ ] **Step 3:** OS_SCENARIOS: add row `| OS17 | Work with typed information | See and change an object's fields and links, see what uses it and what a change affects, create typed entities; never reveal hidden objects |`; extend OS12 acceptance with "a file (text or binary) becomes a model object and is exported identical".
- [ ] **Step 4:** Commit: `docs: lift the freeze and record the applications project decisions`.

### Task 2: guide metadata parser in `mbos-model`

**Files:**
- Create: `arm64/mbos/model/src/guide.rs`
- Modify: `arm64/mbos/model/src/lib.rs` (add `pub mod guide;`)

**Interfaces:**
- Produces:
  ```rust
  pub enum Link { Live, Pinned }
  pub struct GuideFile {
      pub body: String,                          // text without the trailing @ lines
      pub fields: Vec<(String, String)>,         // @field <key> <text value>
      pub links: Vec<(String, String, Link)>,    // @link <key> <guide file name> live|pinned
  }
  /// Trailing lines starting with '@' (after the last non-@ line) are metadata.
  /// Err(Malformed) for an unknown directive, a key failing semantic::valid_key,
  /// an empty or > MAX_VALUE text value, a mode other than live|pinned,
  /// a repeated key, or more than MAX_PROPERTIES entries.
  pub fn parse(text: &str) -> Result<GuideFile, Error>;
  /// Text without metadata, used when `parse` fails: the document is still added.
  pub fn body(text: &str) -> &str;
  ```
  (`semantic::valid_key` is `pub(crate)`, usable inside the crate.)

- [ ] **Step 1: Write failing tests** in `guide.rs`:
  - `plain_text_has_no_metadata`: `parse("Title\nbody\n")` → body `"Title\nbody\n"`, no fields, no links.
  - `trailing_metadata_is_parsed_and_removed`: input `"Links\ntext\n@field topic Collegamenti\n@link see 02-primi-passi.txt live\n@link version 04-storia-e-ripristino.txt pinned\n"` → body `"Links\ntext\n"`, fields `[("topic","Collegamenti")]`, links `[("see","02-primi-passi.txt",Live),("version","04-storia-e-ripristino.txt",Pinned)]`.
  - `at_sign_inside_body_is_text`: `"T\n@field a b\nmore\n"` → body unchanged, no metadata.
  - `guide_metadata_errors_do_not_lose_text`: each of `"T\n@colour x y\n"`, `"T\n@link a f.txt sometimes\n"`, `"T\n@field b@d x\n"`, `"T\n@field a \n"`, `"T\n@field a x\n@field a y\n"` → `Err(Error::Malformed)`, and `body(input) == "T\n"`.
- [ ] **Step 2:** Run `(cd "$(bash arm64/stage.sh)" && cargo test --locked -p mbos-model --lib guide)` → FAIL (module missing).
- [ ] **Step 3:** Implement `parse` and `body` (split off the maximal run of trailing lines starting with `@`; `@field` value is the rest of the line after the key, trimmed).
- [ ] **Step 4:** Run the same command → PASS; run the whole `mbos-model` suite → all pass.
- [ ] **Step 5:** Commit: `model: parse declared fields and links of built-in guide files`.

### Task 3: guide documents with fields and links

**Files:**
- Modify: `arm64/mbos/user/modeld/src/main.rs` (`add_guide`, ~line 193)
- Create: `arm64/mbos/assets/share/mbos/guide/09-collegamenti.txt`
- Modify: `arm64/model-test.py:71-83` (record count)
- Modify: `arm64/mbos/xtask/e2e_mbos.rs` (`GUIDE`, record counts at ~449 and ~718, guide text check at ~722)

**Interfaces:**
- Consumes: `mbos_model::guide::{parse, body, Link}` (Task 2).
- Produces: on a fresh journal, guide object 9 "Collegamenti" has field `argomento` = `Collegamenti`, live link `vedi` → object 2 (`02-primi-passi.txt`), pinned link `versione` → object 4 at its current revision (1). Serial: `modeld: first start: added 9 guide documents, 1 with links`.

- [ ] **Step 1:** Write `09-collegamenti.txt` (Italian, like the other guide files): first line `Collegamenti`, a short explanation of fields, links (live = follows the latest revision, pinned = a fixed revision), "Usato da", and where to see them in Documents; then the three metadata lines above.
- [ ] **Step 2:** In `add_guide`: create every document with `guide::parse(..).map(|g| g.body)` or, on error, `guide::body(..)` plus a `println!("modeld: guide file {f}: metadata ignored")`; remember file name → id; after all creates, for each file with metadata commit one `Change::Properties { id, base: current revision, properties }` by `SYSTEM`, links resolving the file name to its id (`Live` → revision 0, `Pinned` → that object's current revision); an unknown file name drops that file's metadata with a log line. Print `added {n} guide documents, {k} with links`.
- [ ] **Step 3:** Update counts: model-test.py `want = 2 * guide + 1 + 22 + 81` and its message ("guide, 1 guide links record, …"); the first-boot check string to include `, 1 with links`. In `e2e_mbos.rs`: `GUIDE = 9`, every record total `2 * GUIDE + 1 + …`, the per-file guide text check compares against `mbos_model::guide::body`/`parse` output (not the raw file), the `first start` wait string.
- [ ] **Step 4:** Run `python3 arm64/model-test.py "$(bash arm64/stage.sh)"` → `MBOS MODEL ACCEPTANCE PASS` (slow under TCG; CI is authoritative if local time bounds fail, as recorded for H3).
- [ ] **Step 5:** Commit: `modeld: the built-in guide declares fields and links`.

### Task 4: Details panel in Documents (+ e2e, USAGE)

**Files:**
- Modify: `arm64/mbos/user/objects/src/main.rs`
- Modify: `arm64/mbos/xtask/e2e_mbos.rs` (new phase after the explorer opens on the guide)
- Modify: `docs/USAGE.md` (ARM64 desktop section), `arm64/README.md` if it lists the e2e steps

**Interfaces:**
- Consumes: `Client::properties(id, rev) -> Result<(u64, Properties, Option<Reference>), Failure>`, `Client::trace(Reference, incoming: bool) -> Result<Vec<Edge>, Failure>`; `Edge { source, target, resolved_revision, principal, relation: Relation::{Property(String), Schema, RestoredFrom} }`.
- Produces (serial, asserted by e2e): `objects: details object {id} revision {rev}: {f} fields, {l} links, used by {u}`; `objects: followed link to object {id}`.

- [ ] **Step 1: e2e first (fails).** In `e2e_mbos.rs`, after `mbos-02-explorer-guide`: select "Collegamenti" in the list (click), wait for `objects: details object 9 revision 1: 1 fields, 2 links, used by 0`, evidence `mbos-02b-details`; activate (double-click) the `vedi` link row, wait for `objects: followed link to object 2` and `objects: details object 2 revision 1: 0 fields, 0 links, used by 1`, evidence `mbos-02c-used-by`; then select the first guide document again so the rest of boot 1 is unchanged. Run `(cd "$stage" && cargo xtask e2e --only mbos --release --tcg --no-net)` → FAIL at the first new wait.
- [ ] **Step 2:** Add to `Explorer` a `details: WidgetId` list with model `Details(Vec<(Option<u64>, String)>)` (row text; `Some(id)` = activating selects that object), placed as a third column (width 280, label "Details") right of Content; `Msg::FollowLink(usize)` on activate.
- [ ] **Step 3:** `fn show_details(&mut self, ui, id, rev)`, called from `show_rev`. Rows, in order: `Type: <name> (revision n)` if bound; header `Fields`, one row `key = value` per non-reference property (text quoted, integer, `yes`/`no`) or `No fields`; header `Links`, one row per outgoing `Relation::Property` edge `key → <target name> (live, now revision r)` / `(pinned to revision r)`, or `No links` (RestoredFrom and Schema edges are not listed here: history and the Type row already show them); header `Used by (now)`, one row per incoming edge from another object `<source name> · key (live|pinned)`, or `Not used by other documents`. Names come from the latest `List`/`Search` entries; an id without a name shows `Object <id>`. `Failure::Service(Error::Exhausted)` from either call → a single row `Too many links to show`; any other failure → `Details unavailable` (status bar gets `describe(f)`). Print the serial line.
- [ ] Note: change notices already call `reload`, which re-runs `show` → `show_rev` → `show_details`, so a linked object's change refreshes the panel without new code.
- [ ] **Step 4:** `FollowLink(i)`: if the row has `Some(id)`, set place to `All` (or `Trash` if that entry is trashed), reload with `select = Some(id)`, print the serial line.
- [ ] **Step 5:** Run the e2e → PASS; inspect `target/e2e/mbos-02b-details.png` and `mbos-02c-used-by.png` (rows readable, not clipped, window layout intact) and the existing screenshots for regressions.
- [ ] **Step 6:** USAGE: describe the Details column (fields, links, Used by, follow a link, older revision shows that revision's fields and links, Used by is current).
- [ ] **Step 7:** Commit: `objects: Details panel shows fields, links and what uses a document`.

### Task 5: CI evidence and ROADMAP

- [ ] **Step 1:** Push `arm64-native`; wait for MBOS ARM64 foundation, verification and boot image runs.
- [ ] **Step 2:** Inspect the uploaded `mbos-02b-details` and `mbos-02c-used-by` screenshots from the CI artifact.
- [ ] **Step 3:** ROADMAP entry "ARM64 S1 Details panel": commits, run links, check counts, screenshots inspected; residuals: hidden-endpoint UI test waits for durable ACL; `Exhausted` path not reached by a fixture; different links per revision not exercised until step 3. Commit `docs: record step 1 evidence` and push.

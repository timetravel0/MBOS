# Thread view and kitchen-renovation demo (ARM64): project design

Status: draft for owner approval, 2026-12-10. ROADMAP remains the only
place for verified status.

## Intent

The owner does not yet see the potential of MBOS. The model core and the
Documents application already store information as objects with identity,
history, typed fields and links (applications steps 1–7, commit 6194526),
but nobody has seen the result as a whole. This project makes it visible:

1. **Thread**, a new desktop application that draws the information linked
   to a selected object as a graph: what it rests on (sources) and what uses
   it (consumers), several hops deep, so the user can evaluate its
   traceability and run an impact analysis by looking at it.
2. **The kitchen-renovation demo**: the reference use case of the
   2026-12-08 design driven end to end in the emulator (rows 1–9 and 11),
   ending on the Thread view of the decisions document.

Success: the owner opens Thread on the decisions document and sees, in one
picture, the quote, the contractor and the floor plan it rests on, what
depends on it, and which of those a change would affect.

## Goals

- G1. See the linked information around one object as a picture: boxes for
  objects, arrows for links, live and pinned visibly different.
- G2. Traceability: follow sources (outgoing links) and consumers (incoming
  links) up to a bounded depth in both directions from the focus.
- G3. Impact: highlight every object a change to the focus would reach
  through live links; show pinned dependants as not affected.
- G4. Navigate the thread with the mouse and the keyboard.
- G5. The demo, recorded with real emulator screenshots, reboot and power cut.

## Non-goals

- No editing in Thread (fields, links, text). Changes stay in Documents and
  the Editor.
- No "as of" thread in this project: `AsOf` returns one object's outgoing
  links, not incoming ones, so a historical graph would be incomplete.
  Documents keeps its per-object "As of" view. Later, if wanted.
- No free layout (dragging boxes), zoom, image export or launcher entry.
- No change to the Linux profile, the journal format or the model core.
- Row 10 of the use case (sharing with a partner) waits for the durable ACL.

## Anti-goals (a failure even if it works)

- Thread can write anything, or holds more rights than the Documents that
  opened it.
- The picture shows a name, id, box or count of an object the principal
  cannot read.
- A pinned link drawn or highlighted as if a change would propagate along it.
- A cut-off thread presented as complete: every bound reached is said on
  screen.
- The demo declared done without screenshots inspected and CI green.

## Constraints

- One authoritative journal; Thread only reads through `modeld` and its
  `may()` check. No second store, cache file or index.
- Existing requests only for reading: `List`/read requests for names,
  `ReadProperties`, `Trace` (outgoing and incoming), `Impact`. These already
  filter hidden endpoints and are bounded (`Exhausted`).
- Mouse-first with keyboard accessibility (AGENTS.md).
- vibe-app UI conventions; drawing with the existing `ui` canvas widget
  (lines, rectangles, text, as the system monitor's graphs do).

## Approaches considered (where the graph lives)

- **A. Separate Thread app, opened from Documents with a read-only channel
  (owner choice, 2026-12-10).** Same principal as Documents, no new account,
  no write rights. Needs one new delegation request and an ADR.
- B. A thread view inside Documents. No trust change and keeps decision D1,
  but Documents is already ~2,200 lines and it is not the separate pane the
  owner asked for.
- C. Separate app with its own launcher grant. A second principal that can
  read everything: more to protect and review, for no user benefit over A.

This supersedes D1 of the 2026-12-08 design for the graph view only; the
Details panel stays in Documents.

## Design

### Trust change: read-only delegation (ADR-0025)

- New request `DelegateRead` (new wire tag; existing tags unchanged): returns
  a channel bound to the caller's principal and grant generation, unscoped,
  with `write = false`, `backup = false`. Refused like `Delegate` when the
  grant is not live, the service failed, or the caller is a governance
  channel; refused for an object-scoped caller (a scoped Editor cannot
  widen itself to the whole store).
- On that channel every write, type, import, restore, backup and delegation
  that could restore write is refused by `may()` (`Operation::Write` needs
  `who.write`; `Propose` is already false). Revocation and generation change
  apply as to any channel; the channel counts against the principal's slots.
- Documents calls it when the user asks for the thread and starts
  `/bin/thread --object <id>` with the handle, as it starts the Editor today.
- Threat-model entry: what Thread can read equals what Documents can read;
  the residual that a broad channel reads everything until the durable ACL
  (P0) exists is unchanged and restated.

### Building the thread

- From the focus, breadth-first in both directions up to **3 hops** each
  way: outgoing `Trace` of each object's current revision (sources), incoming
  `Trace` (consumers). Each object appears once, in the column of its first
  discovery; an object reached both ways (a cycle) stays where first found
  and its other arrows are drawn back to it.
- Bounds, all shown on screen when reached: at most **48 boxes** and
  **96 trace requests** per drawing (48 boxes traced both ways, so the box
  bound, not the request bound, is the one normally reached); past a bound, the frontier node gets a
  "+N more" marker built only from edges already returned (readable). A
  `Exhausted` reply for a node marks it "too many links to show", never a
  partial list for that node.
- Edge label: the field name (`quote`, `contractor`); schema bindings and
  "restored from" drawn as thin grey arrows with that label.
- Box: name, type name if bound, current revision; files marked as files.

### Layout and look

Deterministic layered layout, no physics: focus in the centre column,
sources in columns to its left (hop 1, 2, 3), consumers to its right;
within a column, sorted by name. Live link: solid arrow. Pinned link:
dotted arrow, labelled with the pinned revision ("pinned r2"). Colours from
the theme, and every distinction also carried by line style or text, not
colour alone.

```
 ┌ Thread: Decisions ──────────────────────────── [Impact] [Back] ┐
 │ Quote r2 ┄┄pinned r1┄┄┐                                         │
 │ Mario Rossi ──contractor──▶ ┏━━━━━━━━━━┓ ──▶ Budget ──▶ Plan     │
 │ Floor plan ──plan─────────▶ ┃Decisions ┃ ┄┄▶ Site notes          │
 │                             ┗━━━━━━━━━━┛                         │
 │ ◀ sources                                        consumers ▶     │
 │ Selected: Mario Rossi · Person · r3 · changed by user, 12 Mar    │
 └──────────────────────────────────────────────────────────────────┘
```

### Interaction

- Click a box: select it; the bottom strip shows name, type, revision,
  last change (who, when, reason) from data already readable.
- Double-click or Enter: make it the focus and rebuild. Back returns to the
  previous focus.
- Tab / arrow keys move the selection between boxes; Enter refocuses;
  Escape clears Impact.
- **Impact** button: `Impact(focus)`; affected boxes highlighted with their
  distance; pinned dependants drawn but marked "not affected (pinned)";
  affected objects outside the drawing counted as "N more affected, not
  shown" (from the `Impact` reply, which is already readable-only).
- Change notices for any drawn object rebuild the thread (a delegated
  read-only channel must receive them; tested, see Evidence); if `modeld`
  restarts, Thread says the store is unavailable (as the Editor does).

### The demo (final acceptance)

A new `xtask e2e` MBOS scenario, driven with the mouse, real screenshots:

1. Import quote (a small synthetic PDF-like binary) and floor plan (a small
   PNG) from `/data`.
2. Define type "Person" (required email); create "Mario Rossi".
3. Decisions document: link quote pinned, contractor live, floor plan live.
4. Import revised quote as a new revision of the same quote; Decisions'
   pin still names revision 1.
5. Documents "Used by" on the quote.
6. Change Budget (linked live from Decisions): impact preview before save.
7. Search `email:rossi`.
8. "As of" the time recorded after step 3 shows the old decision (the test
   cannot wait until "12 March"; the recorded time stands in for it).
9. History shows who, when, source and reason of the link change.
10. Back up (row 11); reboot; power cut during a save. "Intact" means:
    after reboot the interrupted save is either wholly present or wholly
    absent, every earlier committed revision is unchanged, and the journal
    verifies.
11. Open Thread on Decisions; screenshot; Impact on; screenshot; refocus on
    the quote; screenshot.

Fixture files are synthetic test bytes, never real documents or secrets.

## Evidence required (per AGENTS.md)

- Positive: the demo above; Thread draws the guide's linked documents.
- Negative: `DelegateRead` channel refused every write/type/import/restore/
  backup/delegate-with-write request, including `DelegateObject` with
  `write = true` (guest `model-test.py`); plain `Delegate` from it yields a
  channel that is still read-only; scoped Editor
  cannot call `DelegateRead`; revoked principal's Thread refused; hidden
  object never drawn (scoped-principal guest test, as for Trace today);
  bounds reached shown on screen (host test with a large synthetic graph).
- Notices: a `DelegateRead` channel receives the change notice for an
  object another channel of the same principal revises.
- Recovery: modeld killed with Thread open; power cut during the demo save.
- Regression: existing desktop e2e and model acceptance unchanged.
- Footprint and draw time of a 48-box thread measured (advisory).
- USAGE and the built-in guide updated; ROADMAP only after CI is green.

## Builder's calls (owner may override)

Depth 3, 48 boxes, 96 requests; layered layout; Thread opened from a
Documents button "Thread" (shortcut Ctrl+G; Ctrl+T is already "As of"); fixture contents; message
wording; test names; order of work. Suggested order: ADR + `DelegateRead`
→ Thread read-only drawing → Impact and navigation → demo scenario.

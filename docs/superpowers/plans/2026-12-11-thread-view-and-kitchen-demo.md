# Thread view and kitchen-renovation demo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A read-only Thread app that draws an object's sources and consumers (3 hops each way) with live/pinned links and an Impact overlay, opened from Documents, plus the kitchen-renovation demo driven end to end in QEMU.

**Architecture:** `modeld` gains one request, `DelegateRead` (wire tag 31), that hands out an unscoped `write=false` channel. Thread (`/bin/thread`) receives that channel from Documents. A dependency-free pure library (`user/thread/src/lib.rs`: thread building, bounds, layout, hit-testing, navigation, impact marks) is host-tested. The binary (`main.rs`) only feeds it model replies and paints a `vibe-ui` canvas. The demo is a new e2e phase file, `e2e_kitchen.rs`.

**Tech Stack:** Rust 2024 stable, vibe-ui canvas, mbos-client/mbos-model, QEMU via `cargo xtask`, guest checks in `mbos-test`, `arm64/model-test.py`.

**Spec:** `docs/superpowers/specs/2026-12-10-thread-view-and-kitchen-demo-design.md` (commit ab8a5b5)

## Global Constraints

- Thread only reads through `modeld`; no cache file, index or second store.
- Bounds: depth **3** each way, at most **48** boxes, at most **96** trace requests per drawing; every bound reached is said on screen.
- `Exhausted` for a node → "too many links to show" on that node, never a partial list.
- Live link solid; pinned link dotted and labelled `pinned rN`; every distinction carried by line style or text, not colour alone.
- Nothing hidden is ever drawn or counted: Thread uses only what `modeld` returned.
- Documents opens Thread with a "Thread" button and **Ctrl+G** (Ctrl+T is already "As of"; this overrides the spec's shortcut).
- No launcher entry, no editing in Thread, no dragging or zoom, no "as of" thread.
- Fixture files are synthetic bytes only. No real documents and no secrets.
- Keep the upstream pin; MBOS changes to upstream files go through `arm64/patches/0001-mbos-model-service.patch` only.
- USAGE and the built-in guide are updated; ROADMAP only after CI is green.

## Review Focus

1. **A focus object with no links.** Thread shows the one box and "No links", never an empty canvas. Test: `lone_focus` (Task 2).
2. **A cycle (A uses B, B uses A).** Each object is drawn once and both arrows are present, with no infinite loop. Test: `cycle_drawn_once` (Task 2).
3. **The focused object is deleted or becomes unreadable while Thread is open** (Trash, revoke). Thread says "This object is no longer available", keeps the old picture and doesn't crash. Test: guest check `thread_target_revoked` (Task 1) plus the `Unavailable` state in `apply_change` (Task 4).
4. **Long names.** Box text is truncated with "…" inside the box, and the full name shows in the bottom strip. Test: `long_name_truncated` (Task 2).
5. **A window too small for 7 columns.** Columns shrink down to a minimum box width, then the outer columns are hidden with "‹ more" / "more ›" on the edge, never overlapping boxes. Test: `narrow_window_hides_outer_columns` (Task 2).

---

### Task 1: `DelegateRead` and ADR-0025

**Files:**
- Create: `docs/adr/0025-arm64-read-only-delegation.md`
- Modify: `arm64/mbos/model/src/proto.rs` (enum `Request` ~l.94, encode ~l.311, decode ~l.376, round-trip list ~l.870)
- Modify: `arm64/mbos/user/modeld/src/main.rs` (`handle` match ~l.577, loop delegation match ~l.1096, `fn delegate` l.1005)
- Modify: `arm64/mbos/client/src/lib.rs` (next to `delegate_object`, ~l.393)
- Modify: `arm64/mbos/user/mbos-test/src/main.rs` (new `fn read_delegation`, called from `first`)
- Modify: `docs/THREAT_MODEL.md` (ARM64 profile section, l.127+)

**Interfaces:**
- Produces: `Request::DelegateRead` (tag 31, no payload); `Client::delegate_read(&mut self) -> Result<Handle, Failure>`; `modeld` `delegate(svc, who, scope: Scope, conns)` where `enum Scope { Same, Object(u64, bool), ReadOnly }` replaces `Option<(u64,bool)>`.

- [ ] **Step 1: Write the failing proto test.** Add `Request::DelegateRead` to the round-trip list at proto.rs ~l.870, and add `assert_eq!(Request::DelegateRead.encode(1)[4], 31)` (the tag byte follows the u32 seq).
- [ ] **Step 2: Run** `cargo test --manifest-path arm64/mbos/model/Cargo.toml`. Expected: compile FAIL (no variant).
- [ ] **Step 3: Implement** the variant, encode `w.u8(31)` and decode `31 => Request::DelegateRead`. In `modeld`:
  - Add `Request::DelegateRead` to the `Err(Malformed)` arm at l.577.
  - Map it to `Scope::ReadOnly` in the loop at l.1096.
  - In `delegate`, after the governance check, `Scope::ReadOnly` does `if who.object.is_some() { return Err(Error::Denied) }`, then sets `who.write = false`. `backup` is already cleared.

  Add `delegate_read` to the client, matching `delegate_object`.
- [ ] **Step 4: Run** the model tests again. Expected: PASS.
- [ ] **Step 5: Write the guest checks** in `fn read_delegation(t: &mut T, ctl: &Control)`. Each is one `t.check(...)` with the quoted label:
  - `"read-only: every write refused"`: on `ro = Client::from_handle(a.delegate_read()?)`, these all return `Err(Failure::Service(E::Denied))`: `Create`, `Write`, `Set`, `Restore`, `WriteProperties`, `DefineSchema`, `BindSchema`, an `Append` + `Note` import, `PutBytes`, `Backup{offset:0}`, `RestoreBackup`, `PreviewText`.
  - `"read-only: reads work"`: `List`, `Read`, `Trace` both ways, `Impact`, `ReadProperties`, `History` and `AsOf` succeed.
  - `"read-only: cannot regain write"`: `ro.delegate_object(id,true)` is Denied. `Client::from_handle(ro.delegate()?)` refuses `Write`. `Client::from_handle(ro.delegate_object(id,false)?)` refuses `Write`.
  - `"scoped editor cannot widen"`: `scoped = a.delegate_object(id,true)`, then `scoped.delegate_read()` is Denied.
  - `"read-only: receives change notices"`: `a` writes object `id`; `ro` sees `(id, rev)` in its changes after its next request.
  - `"read-only: hidden endpoints filtered"`: repeat the hidden-endpoint `Trace`/`Impact` check of `semantic_graph` (l.893) over a `delegate_read` channel of the principal that cannot read the hidden object.
  - `"thread_target_revoked"`: revoke `a`'s principal through `ctl`, then `ro.list()` is Denied.
- [ ] **Step 6: Run** `bash arm64/stage.sh` and then `python3 arm64/model-test.py "$STAGE"`. Expected: the new `ok` lines and `MBOS MODEL FIRST PASS`.
- [ ] **Step 7: Write ADR-0025** in the shape of ADR-0024: Context, Decision, Consequences. Cover what is granted, what is refused and why scoped callers are refused. Note that it supersedes D1 of the 2026-12-08 design for the graph view only. Add a THREAT_MODEL row: "Thread reads what Documents reads; a broad channel reads everything until the durable ACL (P0); unchanged residual."
- [ ] **Step 8: Commit** `model: DelegateRead, a read-only channel on the caller's principal (ADR-0025)`.

### Task 2: Thread pure core (build, bounds, layout)

**Files:**
- Create: `arm64/mbos/user/thread/Cargo.toml` (package `thread`, bin `thread` from `src/main.rs`, deps as `objects`)
- Create: `arm64/mbos/user/thread/src/lib.rs`, with `#![no_std]`, `extern crate alloc` and **no dependencies**, so `rustc --test` builds it alone
- Create: `arm64/mbos/user/thread/src/main.rs` (stub `fn main() -> i32 { 0 }` until Task 3)
- Modify: `arm64/host-app-tests.sh` (add `rustc --edition=2024 --test ../mbos/user/thread/src/lib.rs` with output teed to `host-thread.log`, like the editor)

**Interfaces (Produces, all `pub` in lib.rs):**
```rust
pub const DEPTH: i8 = 3; pub const MAX_BOXES: usize = 48; pub const MAX_REQUESTS: usize = 96;
pub enum Kind { Field, Schema, RestoredFrom }
pub struct Link { pub from: u64, pub to: u64, pub label: String, pub pinned: u64 /*0 = live*/, pub kind: Kind }
pub enum Fetch { Links(Vec<Link>), TooMany }          // TooMany = modeld Exhausted
pub struct Node { pub id: u64, pub column: i8, pub more: usize, pub too_many: bool }
pub enum Cut { Depth, Boxes, Requests }
pub struct Thread { pub focus: u64, pub nodes: Vec<Node>, pub links: Vec<Link>, pub cuts: Vec<Cut> }
pub fn build(focus: u64, name: &dyn Fn(u64) -> String, fetch: &mut dyn FnMut(u64, bool /*incoming*/) -> Fetch) -> Thread;
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
pub struct Placed { pub id: u64, pub rect: Rect }
pub struct Layout { pub boxes: Vec<Placed>, pub hidden_left: bool, pub hidden_right: bool }
pub fn layout(t: &Thread, name: &dyn Fn(u64) -> String, width: i32, height: i32, box_w: i32, min_box_w: i32, box_h: i32) -> Layout;
pub fn hit(l: &Layout, x: i32, y: i32) -> Option<u64>;
pub fn fit(name: &str, max_chars: usize) -> String;   // truncates with '…'
```
Direction: a `Link` from `from` to `to` means `from`'s field points at `to`. Outgoing from X (`incoming=false`) puts targets in column −hop (sources, left). Incoming to X puts holders in column +hop (consumers, right).

- [ ] **Step 1: Write the failing tests** in `lib.rs` `#[cfg(test)]`, using a fake `fetch` over a `Vec<Link>` graph:
  - `sources_left_consumers_right`: Decisions→Quote, Decisions→Rossi, Budget→Decisions. Quote and Rossi in column −1, Budget in +1.
  - `three_hops_then_depth_cut`: a chain of 5 to the left. Columns −1..−3 present, no −4, `cuts` contains `Depth`.
  - `cycle_drawn_once`: A→B, B→A, focus A. B appears once (column −1, its first discovery), both links are present, and `build` returns.
  - `box_bound`: focus with 60 consumers. `nodes.len()==48`, `Cut::Boxes`, and the focus has `more == 13` (60 − 47).
  - `request_bound`: a fetch counter never exceeds 96, and `Cut::Requests` is present when it is reached.
  - `exhausted_node`: fetch returns `TooMany` for node X. `X.too_many`, and no node was added from X's side.
  - `pinned_label_kept`: a link with `pinned: 2` survives in `links` with `pinned == 2`.
  - `lone_focus`: no links, one node, empty `cuts`.
  - `column_sorted_by_name`: within a column, `layout` y order follows `name()`.
  - `long_name_truncated`: `fit("Preventivo cucina definitivo rev", 12) == "Preventivo …"`, and its char count is ≤ 12.
  - `narrow_window_hides_outer_columns`: a width that fits 5 columns at `min_box_w` hides columns ±3 and sets `hidden_left` and `hidden_right`; no two rects overlap.
  - `hit_finds_box`: the centre of each placed rect hits its id, and a point between columns hits `None`.
- [ ] **Step 2: Run** `bash arm64/host-app-tests.sh`. Expected: FAIL (items not defined).
- [ ] **Step 3: Implement.** `build` is breadth-first by hop. At each hop it handles the left frontier first, then the right, each in ascending id order, and the focus is traced both ways. It keeps every returned link whose two ends are both drawn, deduplicated by `(from, to, label)`. A node is not traced at |column| == 3. `layout` places columns 0, ±1, ±2, ±3 centred. The box width is shrunk down to `min_box_w`, then outer column pairs are dropped. Rows are evenly spaced and sorted by `name`.
- [ ] **Step 4: Run** host tests. Expected: PASS.
- [ ] **Step 5: Commit** `thread: pure thread building, bounds and layout with host tests`.

### Task 3: Thread app (drawing) and the Documents "Thread" button

**Files:**
- Modify: `arm64/mbos/user/thread/src/main.rs`
- Modify: `arm64/mbos/user/objects/src/main.rs`: a "Thread" button beside the Editor's open action; `Key::Char('g') if m.ctrl => Some(Msg::Thread)` near l.657; a `fn thread(&mut self, ui)` mirroring `open` (l.1967) with `delegate_read()` and `/bin/thread --object <id>`; the l.48 shortcut doc line
- Modify: `arm64/patches/0001-mbos-model-service.patch`: add a `thread` package to the Cargo.lock hunk, like `objects` at patch l.66 (deps `mbos-client`, `vibe-app`, `vibe-rt`, `vibe-ui`)

**Interfaces:**
- Consumes: Task 1 `Client::delegate_read`; Task 2 `build`, `layout`, `hit`, `fit`.
- Produces: serial lines that the e2e waits for, exactly:
  - `thread: window shown`
  - `thread: focus {id}: {n} boxes, {l} links, cuts [{list}]`
  - `thread: drew {n} boxes in {ms} ms`
  - `thread: selected {id}`

- [ ] **Step 1: Implement `main.rs`.**
  - Startup: take the startup channel (as the Editor does in patch l.576–610) and parse `--object ID`.
  - Names, revisions and `is_file` come from `List`.
  - `fetch` maps `Client::trace(Reference{id, revision: 0}, incoming)` edges to `Link`. The `Relation` becomes `Kind`, `Property(key)` becomes the label, and `target.revision` becomes `pinned`. `Failure::Service(Exhausted)` becomes `Fetch::TooMany`.
  - The type name of a box is the name of the target of its `Kind::Schema` link (no extra request).
  - Paint onto a `ui.canvas`:
    - Boxes show the name `fit` to the width, `r{rev}`, the type name, and a "file" tag for files.
    - The focus has a thick border, and the selection is outlined.
    - Live links are solid arrows; pinned links are dotted and labelled `pinned r{n}`; schema and restored-from links are thin grey.
    - Nodes with `more`/`too_many` show "+N more" / "too many links to show".
  - The top bar has the title `Thread: {name}` plus [Impact] [Back]. The bottom strip states every bound reached, and `‹ more` / `more ›` when columns are hidden.
  - All lengths go through `CanvasDraw::px`, and colours come from the theme.
- [ ] **Step 2: Click** selects (`hit`), and the bottom strip shows name · type · `r{rev}` · last change. The last change is who, when and reason from one `History` request for the selection only.
- [ ] **Step 3: Build and look.** Run `bash arm64/run.sh --fresh`, open Documents, select the guide page "Collegamenti", press Ctrl+G and take a real screenshot. Inspect the image: boxes, solid and dotted arrows, and a readable label. Write down what you saw; don't assume it.
- [ ] **Step 4: Add an e2e check** at the end of `impact()` in `arm64/mbos/xtask/e2e_mbos.rs` (l.930). With the document selected, press Ctrl+G, then `wait` for `thread: window shown` and `thread: focus {ID}:` and take `evidence(s, r, "mbos-11a-thread", out)`.
- [ ] **Step 5: Run** `cargo xtask e2e --only mbos` in the stage. Expected: all checks pass, and the screenshot is present in `target/e2e/`.
- [ ] **Step 6: Commit** `thread: draw the thread of an object, opened from Documents (Ctrl+G)`.

### Task 4: Impact, navigation, notices, recovery

**Files:**
- Modify: `arm64/mbos/user/thread/src/lib.rs`, `arm64/mbos/user/thread/src/main.rs`
- Test: lib.rs tests; `arm64/mbos/xtask/e2e_mbos.rs`

**Interfaces (Produces, lib.rs):**
```rust
pub enum Mark { Affected(usize /*distance*/), PinnedNotAffected }
pub struct Marks { pub marks: Vec<(u64, Mark)>, pub not_shown: usize }
pub fn marks(t: &Thread, impact: &[(u64, usize)]) -> Marks;
pub enum Nav { Up, Down, Left, Right, Next, Prev }
pub fn step(l: &Layout, t: &Thread, selected: u64, nav: Nav) -> u64;
pub enum Change { Rebuild, Unavailable, Ignore }
pub fn apply_change(t: &Thread, changed: u64, readable: bool) -> Change;
```
`PinnedNotAffected` applies to a drawn node P that is not in `impact` but has a link `from: P` with `pinned != 0` whose `to` is the focus or an affected node. `not_shown` counts the impact ids that are not drawn.

- [ ] **Step 1: Write the failing tests:**
  - `impact_marks_live_only`: Budget←Decisions (live)←Plan (live), and Notes→Decisions pinned. With impact `[(Decisions,1),(Plan,2)]`, Notes is `PinnedNotAffected`; Decisions and Plan are `Affected(1)` and `Affected(2)`.
  - `impact_counts_undrawn`: an impact id not in `nodes` raises `not_shown` by 1.
  - `arrows_move_within_and_across_columns`: Down goes to the next row in the same column, Right to the nearest row in the next column, and Next follows reading order and wraps.
  - `change_of_drawn_object_rebuilds`: a change to a drawn object gives `Rebuild`, an undrawn one gives `Ignore`, and an unreadable focus gives `Unavailable`.
- [ ] **Step 2: Run** host tests. Expected: FAIL.
- [ ] **Step 3: Implement the lib functions.** In `main.rs`:
  - [Impact] calls `Client::impact(focus)`, draws distance badges and "not affected (pinned)", and says "{n} more affected, not shown" if `not_shown > 0`.
  - Escape clears it.
  - Double-click or Enter refocuses and pushes the old focus onto a back stack. [Back] pops it.
  - Tab, Shift+Tab and the arrow keys call `step`.
  - Client `changes` are run through `apply_change`.
  - A transport failure means `modeld` restarted. Thread has no channel to reconnect with: it keeps the picture, says "The store is unavailable" (the Editor's wording), stops issuing requests and logs `thread: store unavailable`.
  - Log `thread: impact {id}: {n} affected, {p} pinned not affected, {k} not shown`.
- [ ] **Step 4: Run** host tests. Expected: PASS.
- [ ] **Step 5: Add e2e checks** after Task 3's check:
  - Click [Impact] and `wait` for `thread: impact {ID}:`, then `evidence "mbos-11b-thread-impact"`.
  - Double-click a consumer box, `wait` for `thread: focus`, then Back.
  - Recovery: `kill` modeld as `recovery()` (l.578) does, and `wait` for `thread: store unavailable`. Then take `evidence "mbos-11c-thread-unavailable"`.
- [ ] **Step 6: Run** `cargo xtask e2e --only mbos` and inspect the three screenshots. Expected: PASS.
- [ ] **Step 7: Commit** `thread: impact overlay, keyboard navigation, change notices and service loss`.

### Task 5: The kitchen-renovation demo

**Files:**
- Create: `arm64/mbos/xtask/e2e_kitchen.rs`
- Modify: `arm64/mbos/xtask/e2e_mbos.rs`: make the helpers the demo uses `pub(crate)`: `boot`, `finish`, `wait`, `evidence`, `launch`, `new_window`, `click`, `double_click`, `search`, `live_link`, `type_as_of`, `utc`, `stamped_time`, `quote`, `check_journal`, `disk`, `Report`
- Modify: `arm64/patches/0001-mbos-model-service.patch`: `mod e2e_kitchen;` beside `mod e2e_mbos;` (patch l.1394); `"kitchen"` added to `--only` (l.1307) and to the message; a call block like l.1320 for `crate::e2e_kitchen::run`

**Interfaces:**
- Consumes: Task 3/4 serial lines; Documents' existing lines (`objects: created object`, `objects: impact object`, `objects: search`, etc.).
- Produces: `pub fn run(rest: &[String], quiet: bool, out: &Path) -> Result<(Report, usize), String>`. It uses its own disk, `kitchen-disk.img`, holding `/data/preventivo.pdf` (synthetic bytes with a `%PDF-1.4` header and no real content), `/data/preventivo-2.pdf` and `/data/pianta.png` (a valid 4×4 PNG generated in Rust from a fixed byte array).

- [ ] **Step 1: Boot 1.** Write each step as a `wait` on the existing Documents log line plus a screenshot `kitchen-NN-*`:
  1. Import the quote and the plan (`files()` in e2e_mbos, l.1030, shows the import keys).
  2. Define type "Person" with required `email`, and create "Mario Rossi" (as `types()`, l.1106).
  3. Create "Decisioni". Link `preventivo` pinned, `impresa` live to Rossi and `pianta` live. Record `t3 = stamped_time(...)`.
  4. Import the revised quote as a new revision of the same object, and check that Details of Decisioni still says `pinned r1`.
  5. "Used by" on the quote lists Decisioni.
  6. Create "Budget", linked live from Decisioni. Change Budget and `wait` for the impact confirmation before saving.
  7. Search `email:rossi` gives 1 match.
  8. "As of" `utc(t3)` shows the old Decisioni.
  9. History of Decisioni shows who, when, `import:` source and reason.
  10. Back up (Ctrl+B).
- [ ] **Step 2: Boot 2, the power cut.** Start a save of Decisioni and `wait` for the service's commit-start line (or the keypress being sent). Then save the serial log and `drop(s)` without `quit()`. `Session`'s `Drop` kills QEMU, which is the power cut.
- [ ] **Step 3: Boot 3, the check.** `modeld: ready` appears. Decisioni is at either the previous revision or the new one; record which. Every revision from boot 1 is listed by History. `check_journal(&img)` passes. Then:
  - Open Thread on Decisioni (Ctrl+G). `wait` for the `thread: focus` line, which must show Quote, Rossi and Plan in columns −1 and Budget in +1, and take screenshot `kitchen-20-thread`.
  - Press [Impact] and take `kitchen-21-thread-impact`.
  - Refocus on the quote and take `kitchen-22-thread-quote`.
- [ ] **Step 4: Run** `cargo xtask e2e --only kitchen`. Expected: all checks pass. **Open and inspect** every `kitchen-*.png`, and write down in the commit message what each one shows.
- [ ] **Step 5: Measure.** Record the `thread: drew {n} boxes in {ms} ms` line and the `/bin/thread` size (`ls -l` in the stage's image dir) in the commit message. They are advisory.
- [ ] **Step 6: Commit** `e2e: kitchen-renovation demo end to end with Thread, reboot and power cut`.

### Task 6: Docs and CI

**Files:**
- Modify: `docs/USAGE.md` (Thread: how to open it, keys, what the bounds messages mean)
- Modify: `arm64/mbos/assets/share/mbos/guide/09-collegamenti.txt` (one paragraph in Italian, like the rest of the guide: Ctrl+G opens the Thread). Edit the existing page; adding one changes `GUIDE`/`GUIDE_RECORDS` in e2e_mbos.
- Modify: `.github/workflows/arm64.yml`: make sure `e2e --only kitchen` runs, either through the full `e2e` or explicitly, and that `target/e2e/kitchen-*.png` and the serial logs are uploaded as artifacts, failure screenshots included.

- [ ] **Step 1: Write** the USAGE and guide text.
- [ ] **Step 2: Run** `bash arm64/host-app-tests.sh`, `python3 arm64/model-test.py "$STAGE"` and `cargo xtask e2e` (all). Clippy must be clean on both native profiles. Expected: green.
- [ ] **Step 3: Commit** `docs: Thread in USAGE and the guide; CI runs the kitchen demo`.
- [ ] **Step 4: Push and request an independent review** of the trust boundary: Task 1's diff plus ADR-0025. Add the ROADMAP evidence (CI run link, screenshots) only once CI is green, in a separate commit.

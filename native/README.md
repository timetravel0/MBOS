# MBOS Native

Independent x86-64 GRUB/Rust no_std research kernel for QEMU pc. No Linux
kernel, network, or third-party Rust dependencies.

## Build and run

On Linux install Rust stable, grub-pc-bin, grub-common, mtools, xorriso and QEMU.

```sh
rustup target add x86_64-unknown-none
bash native/build.sh
python3 native/acceptance.py
bash native/build.sh workspace
python3 native/workspace_acceptance.py
python3 native/metrics.py
bash native/run.sh workspace
```

The workspace is a 640x480 native pixel desktop with two overlapping movable,
resizable windows, focus, maximize/restore, close/taskbar restore, mouse and
keyboard. Click objects to select budget, report, contract or history.
Click the numeric field, type digits and Backspace, Enter ends editing.
Review and Commit are separate actions; Escape resets a draft. Tab/H navigate,
+/- adjust the draft or select a historical revision, Q exits. No browser.
Manual runs use dedicated 1 MiB images under native/target; do not use a real disk.

## Architecture and boundaries

- Kernel mediates device access and static scoped capability handles.
- The Ring-3 desktop uses shared assembly widget primitives and bounded graphics
  calls. Report selection launches a separate built-in read-only worker with
  private stack and RX mapping. It yields cooperatively, the desktop renders,
  and the worker resumes with its saved integer registers and stack.
- The budget journal is authoritative: 64 fixed append-only sectors, CRC,
  explicit ATA cache flush and readback. Live report and pinned contract are
  fixed projections. Review is bound to the exact value/revision and a one-use
  input event.
- The probe tests independent boot, two sequential contexts, mailbox, memory
  denial, two-boot recovery and corruption denial. The workspace fixture tests
  QMP keyboard/mouse, window operations, direct edit, review denial, commit,
  separate report worker and recovery. QEMU exits 33 on success, 35 for
  journal failure. Disposable disks are created automatically by tests.

No generalized metamodel, general scheduler, dynamic ELF loader, independent app
compositor, arbitrary-code sandbox, authenticated journal or power-loss
atomicity guarantee. CRC detects accidental corruption, not tampering.
A malformed nonempty journal refuses recovery instead of silently repairing.
Do not load untrusted programs. Native is not a replacement for the Linux
profile until semantic and security parity are demonstrated.

## Footprint and regression control

The CI builds both native profiles and the parent commit on the same runner.
`metrics.py` reports nonblank tracked Rust/assembly lines by component,
external Cargo package count, ELF bytes, summed PT_LOAD memory bytes and ISO
bytes for both profiles. PT_LOAD is static mapped ELF footprint, not actual
runtime RAM usage. Initial ceilings are 256 KiB ELF, 1 MiB PT_LOAD and 16 MiB
ISO per profile, zero external packages; any dependency or budget increase
requires review. Per-change growth beyond max(4 KiB, 10%) for binaries or
max(100 lines, 10%) for source fails CI. These are guardrails, not performance
targets; do not compress source or sacrifice safety to satisfy them.

The acceptance fixtures report host-observed QEMU boot and UI transaction
timings in JSON. These are wall-clock measurements including emulator and
input/polling overhead, not isolated kernel latency. No timing thresholds
beyond existing timeouts, because shared CI runners vary. Actual guest
resident memory and internal operation latency remain future instrumentation.
The roadmap is authoritative for milestone evidence.

The runtime has two fixed contexts and saves all 15 integer GPRs plus the
IRET frame. A legacy PIT one-shot IRQ preempts the report worker after a
nominal 10 ms slice; the desktop explicitly resumes it, with a maximum of 16
slices before termination. The desktop and kernel are not preempted, and the
input syscall still polls synchronously. No FPU/SIMD state or arbitrary program
execution is supported. The fixture checks preemption before voluntary yield
and verifies registers/private stack after resumption. The budget exhaustion
path is not independently exercised yet. This is not a general sandbox.

## Native metamodel boundary

The initial schema declares stable numeric object IDs, kinds, authority and
live/pinned references. Projection reads go through a common resolver;
pinned reads resolve the exact disk revision instead of a copied value.
Journal writes and replay enforce the amount type/range and authority;
impact is derived from declared live edges. The catalog is still built-in
and limited to three objects, with one numeric property and one-hop references.
No dynamic creation, persisted schemas, general graph or host format parity.

## Behavioral regression scenarios

The probe independently decodes disk bytes and CRC and runs separate disposable
images for checksum corruption, wrong actor/revision/initial value with valid
CRC, out-of-range values, gaps, nonzero reserved bytes and torn records.
Every rejected image must remain byte-for-byte unchanged. The desktop fixture
checks exact persisted revisions, out-of-range numeric input, abandoned review
and read-only reboot without mutation. No production state is used.
The footprint comparison additionally anchors to the pre-metamodel commit
until the regression is resolved and reviewed; a failed parent cannot reset
that budget. No limit increases.

Run the host-side production-module behavioral suite without QEMU:

```sh
rustc --edition=2021 --test native/behavior.rs -o /tmp/mbos-behavior
/tmp/mbos-behavior --nocapture
```

The harness imports the actual native journal and metamodel source and replaces
only the disk adapter with a thread-local faultable memory device. Eight named
scenarios cover financial boundaries, immutable contract projection, stale and
competing writes, full journal, read/write failure, ambiguous successful write
with failed readback, torn write, and recovery read failure. This does not prove
physical ATA behavior or power-loss atomicity; QEMU acceptance remains required.
No new production code or dependency is introduced by the harness.

The journal now accepts additional typed scalar objects (IDs 4..63) in the
same sequential log, preserving the legacy budget format. Kind 1 is progress
0..100, kind 2 boolean, kind 3 bounded amount. Identity/kind is immutable,
creation requires previous revision 0, updates require the object's exact
previous global sequence. No second authoritative store. The probe-only ABI
creates and updates project progress and engineering test result, verifies
stale/type/authority denial and reopens the exact persisted values after reboot.
The workspace still edits only Budget via review; extra objects have no GUI or
general user-facing write API yet. No persisted ontology or relation creation.

## Product direction

See ../docs/OS_SCENARIOS.md for the OS-first acceptance contract. Budget,
project progress and engineering pass/fail are fixtures for the model engine,
not intended desktop applications. The next user-facing slice is a persistent
note/object explorer and editor with shared authorized object access.

Graphical acceptance saves actual QEMU framebuffer screenshots as PNG in
`native/target/ui-evidence/`, alongside serial logs. Captures cover initial
 desktop, live/pinned/history views, window operations, denied commit, review,
 successful commits, direct input, abandoned draft and restart. CI uploads
 `mbos-native-ui-evidence` even on failures; failure screenshot is best effort
 if the emulator remains reachable. No new guest code or dependency.

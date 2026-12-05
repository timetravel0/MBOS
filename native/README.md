# MBOS Native

Independent x86-64 GRUB/Rust no_std experiment with QEMU pc IDE storage.
Build on Linux with Rust stable, grub-pc-bin, grub-common, mtools, xorriso, QEMU.

```sh
rustup target add x86_64-unknown-none
bash native/build.sh
python3 native/acceptance.py
```

The fixture creates a disposable disk, boots twice and corrupts a record to
check fail-closed recovery. Fixed ring-3 tasks run sequentially with distinct
stack frames, static kernel-owned handles and a single-message mailbox.
A fixed 64-sector append-only budget journal uses CRC, explicit cache flush
and readback before updating memory. The journal is not the Linux ASOT
format, not authenticated and not proven power-loss atomic. A torn nonempty
record causes refusal, not automatic repair. No arbitrary code, scheduler,
full independent address spaces, dynamic handles, general IPC or GUI.
Do not load untrusted programs. QEMU exit 33 means fixture success; 35 means
journal failure. Manual run uses target/native-data.img (1 MiB); only use
a dedicated image. No Linux kernel or copied upstream source.
The roadmap is authoritative.

## Model Workspace

Build and start the separate interactive profile:

```sh
bash native/build.sh workspace
bash native/run.sh workspace
```

VGA 80x25 native text-mode panels, PS/2 keyboard, no Linux or web UI. The
fixed Ring-3 client requests keyboard events and commands; kernel-owned
renderer and transaction logic draw model projections. +/- changes the
transient draft by 1000; P reviews impact; Enter commits only the exact
reviewed value and revision; Esc cancels; Q exits. The probe's automatic
write syscalls are disabled in this profile. Separate default workspace disk.
The report/contract are fixed projections of one budget, not general model
objects or a dynamic graph. This is not a pixel GUI, general userspace
compositor, independent desktop applications or semantic parity. No mouse,
scheduler, user-controlled arbitrary text, authentication or network.
The GUI fixture uses QMP keyboard events, screenshot nonblank check and
reboot persistence, with no credentials.

## Pixel workspace

The same workspace profile now requests QEMU std VGA banked VBE 640x480x8.
The fixed Ring-3 program composes the layout using bounded rectangle, text
and number primitives. The kernel owns the device, validates coordinates,
colors and read-only text pointers and exposes authorized budget fields and
historical journal values. Tab cycles budget/report/contract/history; H opens
history; +/- selects a revision there. Only Budget permits edits. An input
command must consume a matching pending PS/2 event; review remains bound to
exact revision/value. The display client is still trusted built-in code, not
an independent compositor or trusted confirmation UI against malicious apps.
No generalized ontology or arbitrary object creation yet. No new Rust crates.

## Windowed desktop

The workspace now has two movable overlapping windows (Objects and Inspector),
focus/z-order, title-bar drag, close and taskbar restore, a software pointer and
clickable draft/review/commit/reset controls. PS/2 mouse input is enabled and
polled along with keyboard input. Rendering remains in the fixed Ring-3 client;
geometry/hit testing and one-use mutation events are enforced by the trusted
kernel UI adapter. Keyboard shortcuts remain optional. The QEMU fixture now
injects relative mouse events and checks selection, drag, close/restore and
review-gated mouse commit. This is not a general-purpose multi-application
window server, resize/maximize, arbitrary app isolation, or a trusted desktop
against hostile clients. User code mapping expands to two RX pages only.

Window controls now include shared dynamic chrome, maximize/restore and
bottom-right resize grips. Minimum sizes preserve all existing controls;
windows can enlarge to the available desktop. The history panel has clickable
previous/next buttons. Content remains fixed at its minimum layout, with extra
space rather than responsive reflow. This is still a fixed two-window client,
not a generic independent application compositor. The test suite extends the
mouse scenario to maximize, restore and resize.

## Shared controls and numeric editing

The built-in client shares Button and NumberField drawing macros in addition
 to shared window chrome. Click the draft field to enter a new amount using
 digits and Backspace; Enter ends editing, Escape resets the draft. Review and
 Commit remain separate explicit actions. Input is bounded to 999,999,999 EUR,
 and the kernel consumes a matching physical input event for each edit.
 This is a numeric field, not a general Unicode text editor or a standalone
 toolkit library. The mouse fixture enters 72500, corrects a digit and commits
 through the review flow, then verifies recovery.

## Built-in application runtime

The assembly toolkit and desktop are now separate source units. Opening Report
 launches a distinct built-in Ring-3 worker with its own RX page and private
 stack. The desktop code pages are unmapped during execution; the worker can
 read through its own handle but cannot use desktop handles, write the budget
 or invoke desktop graphics calls. The kernel restores the desktop after the
 worker returns. This is a sequential launch/return runtime, not a scheduler,
 ELF loader, independent app window, or general sandbox. The desktop still
 renders the report projection through its own read grant. The worker is
 deliberately tiny and exists to prove the application boundary.

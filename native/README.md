# MBOS Native

A deliberately small independent x86-64 kernel experiment. GRUB Multiboot2
loads Rust no_std; a 32-bit bootstrap enters long mode, identity maps 1 GiB
and starts a serial demo. No Linux, no external Rust crates, no copied vibeOS
source. Reuses MBOS capability predicate directly. The in-memory budget
demonstration exercises live/pinned values, optimistic revision, wrong principal
and stale generation rejection. These are logic assertions in ring 0, not
security isolation or a durable ASOT implementation.

Build on Linux with Rust stable, grub-pc-bin, grub-common, xorriso, QEMU:
```sh
rustup target add x86_64-unknown-none
bash native/build.sh
python3 native/acceptance.py
```
Run manually: bash native/run.sh (QEMU exit status 33 denotes demo success).

Trusted GRUB and VM; no IDT, exception recovery, user mode, physical allocator,
scheduler, real handle table, IPC, storage, signature verification or graphical
client yet. The initial mapping is supervisor-only and not W^X. No untrusted
code must be loaded. Next: page-granular protection and ring 3 exception/syscall
entry, then kernel-owned handles and IPC, then a durable model service. Keep
the Linux implementation unchanged. The roadmap is authoritative.

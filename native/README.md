# MBOS Native

Independent x86-64 GRUB Multiboot2 / Rust no_std experiment. Build with Rust
stable, grub-pc-bin, grub-common, mtools, xorriso and QEMU:

```sh
rustup target add x86_64-unknown-none
bash native/build.sh
python3 native/acceptance.py
```

The boot fixture checks the original RAM budget demonstration and a fixed
ring-3 program using an interrupt-gate syscall. The CPU enforces supervisor
memory denial; code is read-only and stack non-executable. A TSS provides a
privileged trap stack. Only the exact expected page fault is resumed.
The ring-3 demo has its own temporary scalar value, not the existing model
service. No process scheduler, dynamic loader, multiple address spaces,
durable journal, handle table, real IPC or general exception recovery.
Kernel identity mapping is not W^X; other vectors are not fully handled.
Do not run arbitrary code. QEMU exit 33 is expected on successful fixture.
No copied upstream source. The roadmap is authoritative.

The fixed probe now switches between two sequential ring-3 contexts, with a remapped private stack, kernel-owned static handles, generation change and one-message mailbox. It checks wrong-owner/read-only denial and an unmapped stack address. This is not a scheduler, full independent address spaces, arbitrary-code sandbox or general IPC. FPU context switching and durable storage are not implemented.

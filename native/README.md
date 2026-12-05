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

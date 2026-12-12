# ADR-0009 — Kernel independence as a long-term goal

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: accepted direction, implementation staged.

MBOS is an operating environment today on Linux, not an independent kernel. A custom kernel is not required to prove the value of ASOT/MBSE. It is required only if independence from Linux is a project objective, and introduces substantial driver, memory, scheduler, networking and security obligations.

Keep the model semantics independent of HTTP, UI and FUSE. First extract a transport-independent Model API. The caller supplies the actor (currently local or test identity); do not treat this as authentication. Separate platform services through explicit interfaces when a second implementation exists: persistent storage and atomic commit, clocks, entropy, networking, process execution, file projection. SQLite, Rust std, POSIX and FUSE remain real dependencies; interfaces alone do not port them.

Independent kernel research track: Rust no_std x86-64 QEMU boot; serial console, memory and exception handling; scheduler and isolation; block storage and crash-safe journal; userspace IPC and network stack; port a minimal model service; run the same semantic conformance tests on both backends. Evaluate microkernel/service architecture before committing to it. No claim that the Linux image can boot on the new kernel unchanged. Model the durable desired state and observed state, not each CPU instruction.

Gate promotion on reproducible tests and comparable functionality. Keep Linux deployment supported until the independent kernel reaches parity for the selected vertical slice.

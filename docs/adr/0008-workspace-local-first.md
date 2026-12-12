# ADR-0008 — Local-first browser Workspace

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: candidate, verification pending.

Choose a minimal dependency-free frontend and Rust HTTP prototype for the first vertical slice. React/Axum remain options for the next iteration; keeping Cargo.lock unchanged avoids an unverified dependency expansion in the boot image. All mutations go through Store with expected revisions. Browser actor is local, not user-supplied. QEMU host forwarding binds 127.0.0.1 only, user networking restricted; guest static address 10.0.2.15. Ephemeral random token from guest console; no persistence, no URL token, no cross-origin requests. Local HTTP is not suitable for shared networks. No LAN mode until authenticated identities, sessions, HTTPS and permission tests are implemented. Manual browser acceptance plus automated host and guest API tests. The server is intentionally serial and bounded, not production-grade HTTP infrastructure.

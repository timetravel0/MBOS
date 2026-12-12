# ADR-0016 — Unified secure runtime profile

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: integrated v0.4 candidate, untested in this increment.

A separate secure QEMU boot profile starts one protected Store through the
reference monitor with networking disabled. Legacy DB/HTTP/ModelFS are not
mounted or started in that profile. The root serial console is trusted.
No legacy workspace migration is implicit. Root can use allowlisted semantic
analysis/import through model-admin; restricted clients cannot. Import must
not write runtime-reserved IDs. All governed state shares one journal.

Native manifest v1 defines a fixed entry role, version, dedicated UID,
dependency DAG, read/propose ceiling and memory/CPU lifetime limits. Root
installs an immutable manifest using exact head/payload preview hash. The
manifest never grants permissions: policy and declared capabilities intersect.
Revocation denies new requests immediately and periodic reconciliation stops
workers whose grants are missing. Linux RLIMIT_AS, RLIMIT_CPU and RLIMIT_CORE,
UID/GID, no_new_privs and the existing fixed-worker seccomp filter enforce
bounded worker resources. CPU seconds is a lifetime budget, not percentage.
The worker is a fixed sandboxed readiness process, not an arbitrary executable
or a fully functional GUI application. Five console clients provide separate
operation sets through the same broker; their local allowlists are UX, not the
security boundary. The kernel UID identifies each caller, not an app name.

Continuous reconciliation is best effort every two seconds between bounded
requests, not a real-time guarantee; child liveness is not application health.
Resource limits apply to built-in workers, not external console clients or
Codex/Claude. No general network/device mediation, TLS, per-app arbitrary-code
sandbox, authenticated graphical login, multi-authority, secure ModelFS or
hardware secure boot claim. General applications must not be enabled without
a real sandbox. The v0.4 release remains gated on these and hostile-workload
acceptance. Root/host are trusted. Use disposable Linux VM only.

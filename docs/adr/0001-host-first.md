# ADR-0001 — Host-first development

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: proposed architecture baseline.

Decision: implement the model engine as a portable Rust library and host CLI before independent kernel integration. Separate persistence and platform adapters from model semantics. Use QEMU for future boot experiments.

Rationale: validate user value and correctness before investing in drivers, scheduler and hardware support.

Trade-offs: the first release is an operating environment prototype, not a standalone OS. Host security boundaries limit guarantees. Revisit once UC-01 passes and engine portability is demonstrated.

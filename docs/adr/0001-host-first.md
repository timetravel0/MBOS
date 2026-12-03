# ADR-0001 — Host-first development

Status: proposed architecture baseline.

Decision: implement the model engine as a portable Rust library and host CLI before independent kernel integration. Separate persistence and platform adapters from model semantics. Use QEMU for future boot experiments.

Rationale: validate user value and correctness before investing in drivers, scheduler and hardware support.

Trade-offs: the first release is an operating environment prototype, not a standalone OS. Host security boundaries limit guarantees. Revisit once UC-01 passes and engine portability is demonstrated.

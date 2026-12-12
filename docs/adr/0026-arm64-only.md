# ADR-0026: MBOS is ARM64 only

Status: accepted (owner decision, 2026-12-12). Design:
[ARM64-only design](../superpowers/specs/2026-12-12-arm64-only-design.md).

## Context

MBOS had three profiles: the Linux profile (host Rust core with SQLite, boot appliance,
reference monitor, web gateway, CLI), the paused x86-64 native kernel experiment, and the
ARM64 desktop on pinned vibeOS. The owner uses only ARM64. Every model rule existed twice,
CI booted a Linux appliance, and the documents described several systems.

## Decision

1. MBOS is the ARM64 system only. The Linux profile and `native/` are removed. Their last
   state is git tag `linux-final`.
2. Removal comes before porting. ARM64 features are new `no_std` implementations, not code
   moves, so the tag is enough as reference. The AGENTS.md rule "remove obsolete paths only
   after migration" protects users and data during a migration; the Linux profile had
   neither.
3. Ported to ARM64 later, each as its own project, in this order: durable per-object ACL
   (P0), mandatory governance (P0), baselines / configuration management (with suspect
   links after).
4. Not ported: the web gateway (TLS, sessions, LAN), the host CLI and semantic import with
   AI providers. AI import is to be redesigned for ARM64 with agent governance (v0.5).

## Consequences

- One system, one model implementation, one CI path (ARM64 workflow plus docs and rustfmt
  gates).
- ARM64 temporarily lacks per-object read permissions, multi-authority web approval and
  baselines that the Linux profile had. P0 durable ACL and mandatory governance remain
  open, now as ARM64 work.
- The conformance vectors run against the ARM64 model only; there is no second
  implementation to compare with.
- ADRs that applied only to the removed profiles are marked superseded, not deleted.

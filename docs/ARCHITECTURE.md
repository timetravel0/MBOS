# Architecture — proposed v0.0.1

Human, application and agent clients use a unified model API. A privileged Truth Engine owns governed writes; the host or future microkernel owns scheduling, memory, IPC and device access.

```mermaid
flowchart TD
 U[Human / Apps / Agents] --> A[Model API]
 A --> P[Policy and constraints]
 P --> T[Transaction engine]
 T --> J[Durable journal]
 J --> G[Object graph projection]
 G --> Q[Query and impact analysis]
 T --> E[Execution and reconciliation]
 E --> H[Host OS / future kernel]
 H --> O[Observed state]
 O --> A
```

A transaction checks identity, capability, schema, expected revision, reference integrity and constraints before committing. Journal records and projections must recover consistently after interruption. Projections are disposable; durable committed history is authoritative for managed state. External effects use idempotency keys and explicit observed results; rollback cannot undo arbitrary real-world actions. No attempt to journal CPU instructions or transient memory. Host-first prototype isolates model logic from OS-specific adapters.

## Storage (implemented)
The append-only `journal` is the single source of truth. `revisions` (object revisions), `refs` (one row per reference: source, source revision, target, field, pinned revision or NULL for floating) and `baselines` are projections. Every write and every replayed record passes through the same `apply` step, which checks identity, schema, expected revision, reference integrity and floating-reference preservation before appending. See [ADR-0003](adr/0003-journal-source-of-truth.md).

## Bootable bootstrap
The v0.1.1 appliance uses a Linux kernel, BusyBox initramfs and statically linked Rust Truth Engine. A separate ext4 disk holds authoritative data across boots. Linux provides device and memory services; the boot image is not an independent MBOS kernel. See [boot ADR](adr/0002-boot-first.md).

## Representations (implemented)
`render` projects the model into a read-only directory: data as JSON, documents as Markdown with resolved references, plus a manifest tying every file to a revision, authority and journal digest. Files are a representation, never a source of truth ([ADR-0006](adr/0006-file-projection.md)). A live FUSE view is the planned successor.

## Kernel portability
The model API dispatch is separated from the HTTP adapter in src/model_api.rs. It still uses Store and SQLite. See [ADR-0009](adr/0009-kernel-independence.md) for staged platform boundaries and independent kernel acceptance gates.

## Mandatory OS boundary
[ADR-0012](adr/0012-secure-model-native-os.md) supersedes app-only interpretations. Model objects define durable desired resource state and policies; a platform reference monitor mediates real access. Validated policy is compiled into an enforcement generation rather than interpreted via a database query on every syscall. Applications and AI run outside the privileged boundary. Resource operations use capability-scoped IPC, not direct storage or arbitrary shell access. Observed state is collected separately. Linux isolation is the first implementation; dedicated kernel must pass equivalent security and semantic conformance.

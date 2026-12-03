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

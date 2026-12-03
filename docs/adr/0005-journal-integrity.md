# ADR-0005 — Timestamps, digests and a hash-chained journal

Status: implemented (branch `asot-core`, step 3).

Context: METAMODEL.md specifies a timestamp and digest per revision; SECURITY.md lists journal corruption and forged provenance as threats. v0.1 had neither.

Decision:
- Every journal record gets `ts` (Unix milliseconds), `prev` (digest of the previous record; 64 zeros for the first) and `digest` = SHA-256 of the record's canonical JSON without `digest`. serde_json keeps object keys sorted, which makes the serialization canonical.
- `apply` refuses a record whose `prev` is not the current head or whose digest does not match. Replay therefore checks the whole chain.
- `head` returns the digest of the last record. It commits to the entire history: publishing or storing it elsewhere lets anyone detect later rewrites. A baseline record's `prev` commits to the history up to that baseline.
- `verify` replays the journal into memory (chain, authority and every other rule) and then compares that database's projections with the rebuilt ones. It detects: an edited record (`digest mismatch`), a deleted or reordered record (`chain broken`), an edited projection (`projections differ`).
- New dependency: `sha2` (RustCrypto). The standard library has no SHA-256.

Limits: the chain gives tamper *evidence*, not tamper *resistance*. Anyone with write access can rewrite the history and recompute every digest; this is detected only by comparing `head` with a copy kept elsewhere. Nothing is signed. `ts` is the writer's wall clock: it is recorded, not trusted, and not guaranteed to be monotonic.

Schema version 4 (`journal.digest`, unique). Schema-3 databases are refused.

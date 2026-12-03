# Security and privacy

Threats: unauthorized writes, forged provenance, malicious documents, privilege escalation, concurrent updates, journal corruption and information leakage through graph queries.

Controls proposed: least privilege, explicit actor identity, deny-by-default mutation capabilities, schema validation, optimistic concurrency, durable atomic commit, integrity checks, isolated execution and authorized graph traversal. Hashes detect content differences but do not establish trusted origin or prevent privileged tampering by themselves.

Never treat imported text as executable instructions. Agents propose changes through the same API as other clients. Secrets are references to protected storage, not plaintext journal payloads. Retention and erasure policies must reconcile historical records with privacy; immutable logical history is not a promise of indefinite physical retention. MVP is local and not production-secure.

Implemented: per-object authority on writes and replay (ADR-0004). Identities are declared via `MBOS_ACTOR`, not authenticated.
Implemented: SHA-256 hash-chained journal with `verify` (ADR-0005). This detects edits, deletions and projection drift, but not a complete rewrite unless `head` is kept elsewhere. Records are not signed.
Implemented: object IDs restricted to a safe character set (no path separators, no leading dot) because IDs become file names in rendered views (ADR-0006).

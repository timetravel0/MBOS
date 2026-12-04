# Security and privacy

Threats: unauthorized writes, forged provenance, malicious documents, privilege escalation, concurrent updates, journal corruption and information leakage through graph queries.

Controls proposed: least privilege, explicit actor identity, deny-by-default mutation capabilities, schema validation, optimistic concurrency, durable atomic commit, integrity checks, isolated execution and authorized graph traversal. Hashes detect content differences but do not establish trusted origin or prevent privileged tampering by themselves.

Never treat imported text as executable instructions. Agents propose changes through the same API as other clients. Secrets are references to protected storage, not plaintext journal payloads. Retention and erasure policies must reconcile historical records with privacy; immutable logical history is not a promise of indefinite physical retention. MVP is local and not production-secure.

Implemented: per-object authority on writes and replay (ADR-0004). Identities are declared via `MBOS_ACTOR`, not authenticated.
Implemented: SHA-256 hash-chained journal with `verify` (ADR-0005). This detects edits, deletions and projection drift, but not a complete rewrite unless `head` is kept elsewhere. Records are not signed.
Implemented: object IDs restricted to a safe character set (no path separators, no leading dot) because IDs become file names in rendered views (ADR-0006).

## Mandatory Secure-by-Design development gate
Threat model for the secure runtime profile: [THREAT_MODEL](THREAT_MODEL.md).
See [ADR-0012](adr/0012-secure-model-native-os.md). Every change affecting a trust boundary must document assets, adversaries, data flows, abuse cases, enforcement location, failure behavior and negative acceptance tests. Production/remote claims are prohibited until the corresponding gates pass.

| Boundary | Required control | Negative evidence |
|---|---|---|
| Identity | Authenticated principal, scoped session, no caller-selected identity | impersonation, expired token, replay denied |
| Resource access | Reference monitor, capability checks on read/write/execute | direct file/IPC/device and graph bypass denied |
| AI | Separate constrained credentials, explicit egress, isolated import | injected instructions, unauthorized mutation, secret extraction denied |
| Runtime | Process isolation, quotas, revocation | hostile app cannot read another app or raw journal |
| Persistence | Signed trusted checkpoints, protected backups/keys | truncation/full rehash detected against independent checkpoint |
| Network | Default off; authenticated TLS, rate limits, secure sessions | cross-origin, unauthenticated LAN, credential leakage denied |
| Supply chain | Locked dependencies, SBOM, signed release, vulnerability review | altered artifact rejected |

Current prototype gaps: the development profile uses declared, unauthenticated actors (the secure profile authenticates Linux UIDs, ADR-0018); local token scopes are not object-level read isolation; root/host administrator and direct DB access are outside current enforcement; no verified boot, cryptographic principal signatures, authenticated external checkpoint, or production LAN. Keep experimental local status until remedied. No security bypass claims based only on passing unit tests.

Reference monitor: dedicated local AF_UNIX broker, kernel UID credentials, protected storage, journaled grants and revocation on next request. See ADR-0013 for exact threat scope. Legacy semantic workspace remains experimental and separate; not yet complete mediation of MBOS resources.

ADR-0014 adds conservative all-reference authorization for current document rendering and a fixed-worker service lifecycle. Restricted historical and graph queries remain denied. Root-owned binary and path ancestry checked; absolute request deadline bounds one slow client, but aggregate denial of service remains open. See [ADR-0014](adr/0014-model-native-service-runtime.md).

ADR-0015: fixed x86-64 worker syscall allowlist, readiness before running status, separate scoped agent proposals, and portable generation-aware capability predicate. Offline signature verification is not secure boot. External agents remain outside worker sandbox; no root credentials or arbitrary execution exposed by MCP.

ADR-0016 adds a separate network-off secure boot profile and manifest capability ceiling. Root-only semantic API is not a multiuser solution. RLIMIT and seccomp apply to fixed workers; external agents/clients are not sandboxed by these controls. Do not expose legacy Workspace or ModelFS against the protected database.

ADR-0017: app-call is a bounded fixed computation under existing worker seccomp; local GUI uses authenticated OS UID and is not itself sandboxed. Document proposals recheck dependencies and current app ceiling at approval. File projection is broker-mediated, not a FUSE mount. No LAN exposure or production isolation claim.
Implemented: one identity model (ADR-0018). The journal actor is the authenticated principal (`uid:N` or `runtime-admin`). Delegated writes require an administrator policy grant and are re-checked on replay. Only the secure profile authenticates; the development profile uses declared identities.

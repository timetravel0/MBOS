# ADR-0004 — Per-object authority

Status: implemented (branch `asot-core`, step 2) on the removed Linux profile only (ADR-0026).
On ARM64 the model store leaves authority to `modeld`, whose authorization is principal-wide;
the durable per-object ACL is open (P0).

Context: Manifesto principle 2 ("every authoritative claim has a declared authority and scope") is what turns a source of truth into an *authoritative* source of truth. v0.1 recorded a fixed actor `"local"` and let anyone change anything.

Decision:
- Every revision stores `actor` (who wrote it) and `authority` (who owns the object after it).
- The actor that creates an object with `put` becomes its authority.
- Only the current authority may `put`, `restore` or `transfer` the object.
- `transfer` creates a new revision with the same payload and a new authority. `put` and `restore` cannot change authority.
- Reading and referencing are unrestricted: a document owned by `sales` may reference data owned by `finance`. Baselines can be created by any actor; the creator is recorded.
- Rules live in `apply`, so `replay` rejects a journal containing a write by a non-authority (test `replay_rejects_forged_unauthorized_record`).
- The CLI takes the actor from `MBOS_ACTOR` (default `local`).

Limits: identity is *declared*, not authenticated — anyone who can set `MBOS_ACTOR` or edit the database can act as any actor. Scope is the whole object, not individual fields. There are no groups, roles or delegation. These are needed for R-010 as a security property and are left to v0.2 (OS users or signing keys).

Schema version 3 (adds `revisions.authority`; journal records gain `authority`, baselines gain `actor`). Schema-2 databases are refused.

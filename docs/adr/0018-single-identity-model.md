# ADR-0018 — One identity model: the journal actor is the principal

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: implemented (branch `asot-core`).

Context: the runtime broker (ADR-0013) wrote every change as `runtime-admin` and put the real author in the payload as `_runtime_uid`. Every runtime object therefore had the same authority, so the per-object authority of ADR-0004 protected nothing. Provenance sat in user data instead of the journal `actor` field, and replay could not check who was allowed to write.

Decision:
- The journal `actor` is always the principal that made the change. In the secure profile this is the Linux UID authenticated with `SO_PEERCRED`: `principal(0)` = `runtime-admin`, any other UID = `uid:N`.
- One authorization rule, enforced in `apply` (so also by `replay` and `verify`): an actor may `put` an object if it is the object's authority, **or** if the object belongs to `runtime-admin` and the latest `runtime-policy` revision, itself owned by `runtime-admin`, grants that actor `write` on that object. `restore` and `transfer` still require the authority.
- Replay checks every write against the policy *as it was at that point in the journal*, so revoking a grant does not invalidate past writes and forged writes are rejected.
- `_runtime_uid` is removed. Approved proposals are written by the approver (`runtime-admin`) and keep `_runtime_proposal`, which links to the proposal record containing the proposer's UID.
- The broker still checks read/write/propose grants before calling the engine (defence in depth).

Profiles:
- **Secure** (`mbos.secure=1`): the broker is the only path. Web and FUSE are not started, and the guest `mbos` wrapper only forwards to the broker.
- **Development** (default): CLI, Workspace web API and ModelFS open the database directly with a *declared* identity (`MBOS_ACTOR`, or `local` for the web API). Same journal format and same rules, but no authentication.

Limits: grants are per object and operation only (no groups, field scopes or expiry). Development-profile identities can still be forged by anyone with access to the database. No migration is needed: the journal format is unchanged, and existing journals with `_runtime_uid` replay as before.

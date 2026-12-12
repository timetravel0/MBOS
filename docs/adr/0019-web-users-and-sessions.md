# ADR-0019 — Web users, sessions, TLS and multi-authority approval (v0.4.x)

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: accepted (owner choices on 2026-12-04); implemented criterion by criterion, see the
[ROADMAP](../ROADMAP.md).

Context: the runtime web gateway (v0.4 criterion 7) is one principal (UID 61900) shared by
everyone who knows the console token; HTTP is unencrypted and loopback only; only root approves.

Decision:
- **Users are broker principals.** The administrator creates a user on the console
  (`user-create`, name and a UID in 62000–62999) and receives a one-time invite code. The user
  sets a password with it (`session-enroll`). Users are journaled objects `runtime-user-NAME`
  (authority `runtime-admin`) holding the UID, the SHA-256 of the pending invite and the argon2id
  hash of the password. Grants, the journal actor and every check stay per UID (ADR-0018): a web
  user is `uid:N`, exactly like a local process.
- **The broker authenticates, the gateway forwards.** `session-login` is verified by the broker,
  which returns a random 256-bit session token; requests carrying `session` are executed as the
  session's UID. Only the gateway principal (UID 61900) may log in or present sessions, so a
  local process cannot use the broker as a password oracle. A compromised gateway can read
  credentials in flight but cannot mint sessions or act as a user without them.
- **Password hashing never blocks the journal.** argon2id (19 MiB, t=2, default parameters)
  runs in the connection thread, at most 2 at a time; the journal thread only compares stored
  values and records the result.
- **Sessions live in broker memory**: idle timeout 30 minutes, absolute 8 hours; a broker
  restart logs everyone out. Enrollment, login, logout, expiry and revocation are recorded in
  `runtime-session-log`; tokens are never written, only who and when.
- **TLS** with rustls; a self-signed certificate generated in the guest on first boot, its
  fingerprint printed on the console (trust on first use); an administrator certificate may
  replace it.
- **Multi-authority approval**: the policy lists, per object, the required number of approvals
  and the approver UIDs; the proposer cannot approve; each approver counts once; any change to
  the object or the policy makes the proposal stale.
- **LAN only behind the gate**: exposing the port beyond host loopback requires TLS and
  sessions, and is refused otherwise.

Consequences: three new dependencies (`argon2`, `rustls`, `rcgen`), no OpenSSL. The console
token remains for the loopback gateway principal until the LAN gate. Failed logins are not
journaled yet (rate limits and their audit are criterion 4).

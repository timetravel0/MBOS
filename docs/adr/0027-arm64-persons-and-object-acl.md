# ADR-0027: Persons and a durable per-object ACL on ARM64

Status: accepted (arm64-native). Context:
[users and ACL design](../superpowers/specs/2026-12-12-users-and-acl-design.md) (decisions
D1–D4, builder's calls C1–C9), [plan](https://github.com/timetravel0/MBOS/blob/cd7f30ac5a4275f09ae7d36519575937dd5a3934/docs/superpowers/plans/2026-12-12-users-and-acl.md).
Closes the "principal-wide authorization" residual of ADR-0021 for documents in the
journal; it does not close it for files in `/data`.

## Context

Two people take turns on one computer. Until now every app was bound to one desktop
principal (1000), and any granted channel read and wrote every document. The owner asked
for persons (D1), an administrator who adds persons but cannot read their private
documents (D2), and everything kept in the journal and checked by modeld (D3).

## Decision

1. **Accounts are journal records.** `Account` (name, administrator flag, PBKDF2-HMAC-SHA256
   salt, iterations and hash), `Password`, `Disable`, `Share`, `Unshare`, `Login`,
   `Logout`, `LoginFailed` (record tags 9–16). The ACL (`mbos_model::acl::Acl`) is derived
   by replay, like every other view; `Store::check_change` validates each record (first
   account: SYSTEM, administrator, principal 1000; later ones: by an administrator, next
   principal; password: the person themself; shares: the owner only, never to the owner,
   SYSTEM or 0; the last enabled administrator cannot be disabled).
2. **Who may.** Without accounts nothing changes (the ACL is not enforced). With accounts,
   `Store::can(principal, id, write)` decides on top of the existing channel checks in
   `may()`: the owner (the principal of revision 1) reads and writes; an object shared to
   a person is readable, and writable with an edit share; SYSTEM's objects (the guide) are
   readable by everyone and writable by administrators; types are objects like any other
   (a type keeps its text and history, and any document can become one: share a type for
   another person to use it); a missing object is allowed to no one, except the id the next
   Create takes. Administrators have no other read right (D2). A share names a person with
   an account.
3. **Hidden links.** A link to an object the reader cannot see is left out of
   `ReadProperties` and `AsOf` replies; trace, impact, search and listings already filter by
   `may()`. An edit (`WriteProperties`, `BindSchema`) is validated as sent; the hidden links
   it did not name are then added back unchanged (C3), so validation never treats a hidden
   target as visible.
4. **Whole-journal operations.** `Backup` and `RestoreBackup` are refused while more than
   one account exists (they would hand every person's documents over, C1); `Usage` is for
   administrators once accounts exist (C2).
5. **Governance.** Proposals need a write right on the target, review and approval need a
   read right (C6).
6. **Login.** `Control::BindLogin` gives modeld a login channel and a notice channel; only
   the control channel holder (the compositor, the guest tests) can send it. A login
   channel carries only `LoginRequest`s (`State`, `Login`, `FirstAccount`). A successful
   login records `Login` and writes a `SessionNotice` (principal, name, administrator) to
   the notice channel; the compositor then binds `model` apps to that principal
   (`apps.conf` caps `login`: the Log out entry; `session`: Documents and People, which
   launched with no session start the login window first and follow the login; other
   `model` apps, the Editor, start without a model channel). The compositor takes one
   notice per login window and forgets a window that closes. `Control::Logout` records `Logout` and revokes the
   principal. Wrong password and unknown name are answered alike, with the same hashing
   work; after 5 failures in a row (any name, one counter) each attempt waits 30 s, doubling
   to 15 min; the counter is journaled (`LoginFailed`, principal 0 for an unknown name) and
   survives restarts (C7). The wait is timed on modeld's monotonic clock from the last
   failure, or from its start after a restart; wall clock times are never used, so a missing
   or jumping clock cannot lock anyone out.
7. **Hashing.** PBKDF2-HMAC-SHA256, 60 000 iterations, 16-byte salt from the kernel CSPRNG
   (`vibe_rt::random`), constant-time compare, on `vibe_crypto`'s HMAC (Ruling R1: vibeOS has
   no third-party crates, so no Argon2id; an attacker with the disk image reads every
   document in clear anyway). A login blocks modeld for the hash (C9).

## Consequences

- Positive: documents are private by default; shares are durable, attributable records
  with history; the decision is in one place (`Store::can`) used by every request path.
- Residual, recorded in THREAT_MODEL: files in `/data` (Home) are not private; the disk
  image is not encrypted, so the hashes and all documents are readable offline; object ids
  are global and the journal bound and preview head are shared (presence and timing side
  channels, C2); one person's failed logins delay the other; the compositor and any holder
  of the model control channel are trusted to bind the right principal; no session lock
  or idle logout; the login window's password field is a dot mask kept by the app (no
  masked widget in vibe-ui).

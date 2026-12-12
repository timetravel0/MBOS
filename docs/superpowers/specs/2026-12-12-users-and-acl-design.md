# Desktop users and durable per-object ACL (ARM64): project design

Status: draft for owner approval, 2026-12-12. ROADMAP remains the only place
for verified status. Scenario: OS10 (protect information); kitchen use case
row 10 (share decisions read-only with a partner).

## Intent

MBOS has one desktop user: the compositor binds every app to principal 1000
(`DESKTOP_USER`), and `modeld` authorizes principal-wide, so whoever uses the
desktop sees everything. The owner wants **people** to have private
information on the same machine: two persons take turns at the same computer,
each logs in, and each sees only their own documents and what others shared
with them. This closes the P0 "durable ACL" on ARM64.

Success: the owner creates an account for a partner, shares "Decisioni
cucina" read-only, logs out; the partner logs in, sees and reads only that
document, cannot change it, and finds no trace of "Budget cucina" anywhere
(list, search, Thread, impact, history); the owner later sees in the journal
who shared what, when, and can tell who could read Budget on a given date.

## Decisions (owner, 2026-12-12)

- D1. The distinction is between **persons**, not programs.
- D2. **Same computer, taking turns** (log in, log out). No remote access.
- D3. The first account is created at first boot and is **administrator**:
  it can add persons but **cannot read their private documents**.
- D4. Approach 1: accounts, password hashes and permissions are **records of
  the one journal**, managed by `modeld`.

## Goals

- G1. Accounts: name, password, administrator flag; first-boot creation;
  the administrator adds accounts.
- G2. Login screen at start and after logout; every app of the session acts
  as that person.
- G3. Per-object permissions: owner, readers, writers. A new object is
  private to its creator. The owner shares with a person as **can read** or
  **can edit**, and revokes.
- G4. Every check that today asks "may this principal read/write" asks the
  object's permissions instead: list, search, read, trace, impact,
  properties, as-of, history, notices, writes, delegation.
- G5. Traceability of access: share, revoke, account creation and password
  change are stamped journal records; "who could read X at time T" is
  reconstructible by replay.
- G6. Documents: **Share…** dialog (person, level, reason), and the owner
  and sharing shown in Details. System bar: current person and **Log out**.

## Non-goals

- Remote access, network login, SSH desktop sessions.
- Groups, roles, inheritance through collections (permissions are per
  object; sharing a collection does not share its members).
- Ownership transfer, account deletion (an account can be disabled).
- Encryption at rest (see Constraints).
- Program-level permissions (an AI agent seeing only some documents): the
  governance project.

## Anti-goals (a failure even if it works)

- A person can find out that a document they may not read exists: its id,
  name, count, size, link, revision number or timing in any reply, notice,
  error or picture.
- The administrator can read another person's private document through any
  desktop path, including password reset followed by login.
- A permission or account change that leaves no attributable record, or
  that a backup restore silently undoes without the restore being recorded.
- A password stored or logged in clear, or compared in variable time.
- The old single-user disk becomes unreadable after the upgrade.

## Constraints

- One authoritative journal; no users file, no second store (AGENTS.md).
- **Privacy holds between desktop users, not against the disk.** The disk
  image is not encrypted; whoever has the host reads everything (THREAT_MODEL
  trusted set). The backup today copies the whole journal: see Design.
- Passwords: a maintained memory-hard KDF, not homemade crypto. vibeOS offers
  only SHA-2 and HKDF. Use the RustCrypto `argon2` crate (`no_std`,
  Argon2id); a new dependency, so its purpose, license (MIT/Apache-2.0) and
  maintenance are documented in LICENSING and reviewed. Parameters sized to
  the guest's memory (builder measures; at least 19 MiB, 2 passes, OWASP
  minimum) and stored in the record so they can be raised later.
- Trust boundary change: ADR, THREAT_MODEL update and independent review
  before merge (AGENTS.md).
- Existing mechanisms reused: `Control` (bind, revoke, generations),
  `may()`, record stamps, change notices, hidden-endpoint filtering in
  trace/impact/search.

## Approaches considered (where accounts and permissions live)

- **1. All in the journal, managed by `modeld` (owner choice).** One source
  of truth; access history is traceable like everything else. Cost: `modeld`
  becomes the identity keeper and needs careful review.
- 2. Accounts in a config file, permissions in the journal: two sources of
  truth, orphaned permissions after a file edit. Against "one journal".
- 3. Accounts in the vibeOS kernel: a deep upstream patch, against reuse,
  with no benefit for the use case.

## Design

### Accounts (journal records)

- `Change::Account { principal, name, admin, kdf, salt, hash }` creates an
  account; `Change::Password { principal, kdf, salt, hash }` changes it;
  `Change::Disable { principal }` disables it. Principals are allocated by
  `modeld` from 1000 upward; names unique, case-insensitive, 1–32 printable
  characters.
- First boot: if the journal has no `Account` record, the login screen asks
  to create the administrator. On an existing single-user journal this
  account takes principal 1000, so it owns every existing object (D-migration,
  see below).
- Only an administrator creates accounts or disables them. A person changes
  their own password (old password required). **No administrator password
  reset** (it would let the administrator log in as the partner, against D3):
  a forgotten password loses access to that account's private documents.
  This is listed as a residual for the owner to confirm.

### Login and sessions

- The login screen is drawn by the **compositor** (it owns the screen and
  the input; no app can draw over it or read the keystrokes). It sends
  `Ctl::Login { name, password }` on its control channel; `modeld` verifies
  the Argon2id hash in constant time and answers with the principal or a
  refusal that does not say whether the name exists.
- Failed attempts: after 5 consecutive failures for a name, `modeld` delays
  that name's next attempt (30 s, doubling to 15 min); kept in memory only
  (a reboot resets it; recorded as residual).
- On success the compositor sets the session principal and binds every app
  it launches to it (today the constant `DESKTOP_USER`). **Log out** in the
  system bar closes the session's apps and calls `Control::revoke` for that
  principal (generation bump: any channel left behind is refused), then shows
  the login screen.
- Login and logout are stamped journal records (`Change::Session`), so the
  audit says who was at the desktop when.

### Per-object permissions

- Owner: the principal of the object's `Create` record; never changes.
- `Change::Share { id, principal, level: Read | Edit, reason }` and
  `Change::Unshare { id, principal, reason }`; only the owner may record them,
  never to themselves, only to an existing enabled account.
- `may(who, id, op)` adds, after today's checks: Read needs owner, Read or
  Edit share; Write needs owner or Edit share. Governance channels keep their
  own rule. The administrator flag grants nothing on objects.
- Schemas (types) are readable by everyone, writable by their owner, so a
  shared document's type can be shown; documented as a deliberate exception.
- Change notices for an object go only to channels whose principal may read
  it at that moment; a revoked share stops them.
- Links to an object the reader cannot see: trace, impact, search and Thread
  already omit hidden endpoints. `ReadProperties` and `AsOf` today refuse
  the **whole** view when one reference target is hidden; with persons this
  would stop the partner from viewing a shared document that links a private
  one. Change: the hidden link is **omitted** from the reply, and nothing in
  the reply reveals that it existed (no count, no placeholder). Writes that
  would drop or change an omitted link are refused as `Conflict` so a reader
  with Edit cannot silently destroy links they cannot see.

### History and "who could read X at T"

- Replay of a prefix already rebuilds the store at any record; permissions
  are part of it, so as-of answers use the permissions **at that time**
  for the requested object (G5). A Details line "Shared with …" lists current
  shares; History lists share/unshare records with stamp and reason. Only the
  owner sees the share list of an object.

### Backup and restore

- Backup copies the whole journal, so it would carry other persons' private
  documents. Backup and restore become **administrator only**, and the
  Documents dialog says plainly that the backup contains every person's
  documents and must be kept as safely as the disk. A restore is itself a
  stamped record of who restored what head (closing the "restore writes no
  record" gap for this path).
- Per-person export is out of scope (later, if wanted).

### Migration

- An existing journal without accounts: every object's owner is the
  principal of its `Create` record, today 1000; the first account created
  takes 1000 and therefore owns all of it. Objects created by other
  principals (tests, governance) keep those owners, invisible to persons
  unless shared. The journal format gains new record kinds; old readers
  refuse a journal with them (fail closed), new readers accept old journals.

### UI (Documents and system bar)

```
 ┌ Share "Decisioni cucina" ──────────────────┐
 │ Person   [ Laura            ▾]             │
 │ Access   (•) Can read  ( ) Can edit        │
 │ Reason   [ per il preventivo          ]    │
 │ Shared with: Laura — can read (12 Dec)     │
 │                    [Remove] [Cancel] [Share]│
 └────────────────────────────────────────────┘
 System bar: "Daniele ▾" → Change password…, Add person… (admin), Log out
```

Mouse-first with keyboard access (Tab, Enter, Escape), like the existing
dialogs.

## Evidence required (AGENTS.md)

- Positive (desktop e2e, screenshots): first-boot admin creation; add
  partner; share Decisioni read-only; log out; partner logs in, sees only
  Decisioni, reads it, opens Thread on it.
- Negative (guest `mbos-test` and e2e): partner's list, search
  (`email:rossi`), trace, impact, as-of, properties, history, notices and
  Thread never show Budget or its id/name/count; partner write refused;
  partner cannot share an object they do not own; admin cannot read the
  partner's private document; wrong password and unknown name give the same
  refusal; rate limit applies; logout revokes channels left open; a
  non-compositor channel cannot send `Login`.
- Recovery: power cut during a share record (wholly present or absent);
  modeld restart mid-session; reboot keeps accounts and shares; old
  single-user disk migrates with every document owned by the first account.
- Regression: existing desktop e2e and model acceptance; conformance vectors.
- Randomized: the hidden-endpoint oracle extended to two persons and random
  share/unshare sequences.
- Footprint: login time (Argon2id) and memory measured; advisory.
- USAGE, built-in guide, THREAT_MODEL, ADR; ROADMAP after green CI.

## Left to the builder

Wire encodings and tags; exact Argon2id parameters within the constraint;
compositor login screen layout; where "Add person…" lives (system bar menu
is the proposal); test fixture names.

## Builder's calls after the builder check (owner delegated, 2026-12-12)

The owner said "develop everything, I test at the end"; these settle the
builder-check questions and override the Design above where they differ.

- C1. **Files are not private.** Privacy covers model objects only.
  `/data/home` (Files, Terminal, Editor on plain files, Export) stays shared
  by every person; the Share dialog and USAGE say so. Per-person home
  directories are a later project. **Backup and restore are refused while
  more than one account exists** (enabled or not): a whole-journal backup in
  a shared directory would hand every document to every person, and a forged
  restore would let the administrator log in as anyone. With one account
  they work as today. Encrypted per-person backup is a later project.
- C2. **Shared counters are residuals, except usage.** Object ids stay global
  and sequential (gaps reveal how many objects others created, and when);
  the journal bound is shared (`Exhausted` and filling it are visible to
  all); the preview head changes with anyone's commit. All recorded in
  THREAT_MODEL. `Usage` (journal fullness) is answered to the administrator
  only.
- C3. **Edit with hidden links:** replies omit properties whose reference
  target the reader cannot read. On `WriteProperties` and `BindSchema`
  `modeld` keeps every omitted entry whose key the request does not name; a
  request naming the same key replaces it (the editor was trusted with Edit).
  No refusal reveals the hidden link.
- C4. **History follows the current permission.** A current share (Read or
  Edit) reads every revision, history and as-of of the object; unsharing
  removes all of it. `may()` stays current-state. "Who could read X at T" is
  answered from the journal's share/unshare records (audit), not enforced
  at T.
- C5. **Objects owned by `SYSTEM` (the built-in guide)** are readable by
  every person and writable by the administrator only. Objects of other
  non-account principals (test, governance) follow the normal rule.
- C6. **Governance channels are subject to the ACL:** proposing needs Edit,
  review and approval need Read on the object. A share may name any
  principal other than the owner and `SYSTEM`; the Share dialog offers
  accounts only.
- C7. **Failed logins are journal records** (`Change::LoginFailed
  { principal }`, stamped), so the delay survives `modeld` restarts; the
  delay is derived from the consecutive failures since the last success.
  Unknown names record nothing and get the same answer and delay as a
  wrong password for the last name tried within 30 s (no per-name oracle).
- C8. Principals: the first account takes 1000; later ones take one more
  than the highest principal seen in any record. `Login` is
  `Ctl::Login { name, password }` with a reply channel handle; `modeld`
  answers once on it and closes it. First account: `Ctl::FirstAccount`,
  refused once any account exists. Other account operations are client
  requests on a person's channel (`AddAccount`, `ChangePassword`,
  `Accounts` list of names for the Share dialog).
- C9. Login blocks `modeld` during Argon2id; measured, advisory.

# Desktop users and per-object ACL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Persons log in at the ARM64 desktop; every model object is private to its owner unless shared (read or edit); accounts, shares and logins are journal records.

**Architecture:** New record kinds in `mbos-model` hold accounts, shares and login outcomes; the `Store` derives an ACL from them. `modeld`'s `may()` consults it; replies omit hidden links; a login channel (bound by the compositor) verifies passwords and tells the compositor the session principal, which it binds every app to. A `/bin/login` app draws the login screen; Documents gets Share and account dialogs.

**Tech Stack:** Rust 2024 `no_std` (mbos-model), vibe-rt/vibe-ui apps, vibe-crypto HMAC-SHA256, upstream patch `arm64/patches/0001-mbos-model-service.patch`, `cargo xtask e2e` in the staged tree.

**Spec:** `docs/superpowers/specs/2026-12-12-users-and-acl-design.md` (its "Builder's calls" section C1–C9 overrides the Design section).

## Global Constraints

- One journal; no users file. Accounts, password hashes, shares, logins, failed logins: stamped journal records.
- New object private to its creator (owner = principal of revision 1). Read: owner or Read/Edit share. Write: owner or Edit share. `SYSTEM`-owned: read by everyone, write by an administrator only (C5). Administrator flag grants nothing else on objects.
- Nothing about an unreadable object in any reply, notice, error or count: same `NotFound`-vs-`Denied` behaviour as today's hidden endpoints.
- Backup and restore refused while more than one account exists (C1). `Usage` answered to administrators only (C2).
- Password KDF: PBKDF2-HMAC-SHA256 over `vibe_crypto` HMAC, 16-byte salt from `vibe_rt::random`, iterations stored in the record (initial 60 000, measured), constant-time compare (Ruling R1 in ledger: replaces the spec's Argon2id).
- Names 1–32 printable chars, unique case-insensitively; password 8–128 bytes.
- First account takes principal 1000; later ones `max(principal in any record, 1000) + 1` (C8).
- Failed-login delay: after 5 consecutive failures for a principal, 30 s doubling to 15 min, from `LoginFailed` records since that principal's last success (C7). Unknown names record nothing and are delayed like the last name tried.
- Old journals (no accounts) stay readable; new record tags are refused by old readers.
- Mouse-first, keyboard accessible; real screenshots for graphical evidence.

## Review Focus

- A reader with Read share writes properties back after an edit and silently drops a hidden link → C3 merge: modeld test `edit_keeps_hidden_links`.
- `Changed` notices still reach a channel after unshare → modeld test `unshare_stops_notices` in mbos-test.
- Search by text of a private object from another person's channel returns it → mbos-test `search_hides_private`.
- First-account request racing a login on a fresh disk creates two administrators → model test `second_first_account_refused`.
- modeld killed between guesses resets the delay → mbos-test `login_delay_survives_restart`.

---

### Task 1: Model records, ACL state and password KDF

**Files:**
- Create: `arm64/mbos/model/src/acl.rs` (ACL state + queries), `arm64/mbos/model/src/password.rs` (PBKDF2)
- Modify: `arm64/mbos/model/src/store.rs` (Change variants, encode/decode, check, apply), `arm64/mbos/model/src/lib.rs` (modules)

**Interfaces:**
- Produces:
  - `Change::Account { principal: u32, name: String, admin: bool, salt: [u8;16], iterations: u32, hash: [u8;32] }`, `Change::Password { principal, salt, iterations, hash }`, `Change::Disable { principal }`, `Change::Share { id: u64, to: u32, edit: bool }`, `Change::Unshare { id: u64, to: u32 }`, `Change::Login { principal: u32 }`, `Change::Logout { principal: u32 }`, `Change::LoginFailed { principal: u32 }` (record tags 9–16).
  - `acl::Access { Read, Edit }`; `Store::acl: acl::Acl` with `accounts: BTreeMap<u32, Account>`, `shares: BTreeMap<(u64,u32), bool /*edit*/>`, `failures: BTreeMap<u32, (u32 /*consecutive*/, u64 /*last time*/)>`.
  - `Store::owner(id) -> Option<u32>`; `Store::can(principal: u32, id: u64, write: bool) -> bool` (rules in Global Constraints; `true` for every principal when `acl.accounts` is empty — single-user journals behave as today); `Store::account_by_name(&str) -> Option<(u32, &Account)>`; `Store::next_principal() -> u32`; `Store::is_admin(u32) -> bool`; `Store::login_delay(principal, now_ns) -> u64` (ns still to wait).
  - `password::derive(password: &[u8], salt: &[u8;16], iterations: u32) -> [u8;32]`; `password::verify(password, &Account) -> bool` (constant time via `vibe_crypto::ct`).
- Checks in `Store::check_change`: `Account` principal unused, name valid and unique, first account must be admin and principal 1000, later accounts need a record principal that is an admin (`rec.principal`); `Password` by the account itself; `Disable` by an admin, never the last enabled admin; `Share`/`Unshare` by the owner, `to` ≠ owner, `to` ≠ `SYSTEM`, object exists; `Login`/`LoginFailed`/`Logout` principal is an account, record principal `SYSTEM`.

- [ ] **Step 1: Write failing tests** in `store.rs` tests / `acl.rs` tests:
  `pbkdf2_rfc7914_vectors` (P="passwd",S="salt",c=1,dkLen=64 → `55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783`; P="Password",S="NaCl",c=80000 → `4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56a1d425a1225833549adb841b51c9b3176a272bdebba1d078478f62b397f33c8d`, first 32 bytes compared via a 64-byte variant), `single_user_journal_allows_all`, `private_by_default`, `read_share_reads_not_writes`, `edit_share_writes`, `unshare_removes_access`, `system_objects_readable_by_all_writable_by_admin`, `only_owner_shares`, `second_first_account_refused`, `non_admin_cannot_add_account`, `last_admin_not_disabled`, `names_unique_case_insensitive`, `principals_allocated_above_seen`, `login_delay_after_five_failures`, `records_round_trip` (encode/decode each new Change), `replay_rebuilds_acl`.
- [ ] **Step 2:** Run `cargo test -p mbos-model --lib` in the staged tree → the new tests fail to compile/fail.
- [ ] **Step 3:** Implement. `password::derive` is RFC 8018 PBKDF2 with HMAC-SHA256, one block (32 bytes) for storage; a `derive_len` helper for the 64-byte vector test.
- [ ] **Step 4:** Run `cargo test -p mbos-model --lib` → all pass, including existing 53 and conformance.
- [ ] **Step 5:** Commit `model: accounts, shares and login records with a derived ACL`.

### Task 2: Wire protocol

**Files:** Modify `arm64/mbos/model/src/proto.rs`.

**Interfaces:**
- Produces requests: `Share { id, to: u32, edit: bool }`, `Unshare { id, to }`, `Shares { id }` → `Reply::Shares(Vec<(u32, String, bool)>)` (owner only), `Accounts` → `Reply::Accounts(Vec<(u32, String, bool /*admin*/)>)` (enabled accounts), `AddAccount { name, password }` → `Reply::Account { principal }`, `ChangePassword { old, new }` → `Reply::Done`, `WhoAmI` → `Reply::Me { principal, name, admin }`.
- Control: `Control::BindLogin` (carries two handles: the login app's channel end and the compositor's notify end), `Control::Logout { principal }`.
- Login channel requests: `LoginRequest::Login { name, password }`, `LoginRequest::FirstAccount { name, password }`, `LoginRequest::State` → `LoginReply::State { has_accounts: bool }`, `LoginReply::Ok`, `LoginReply::Refused { wait_s: u32 }`. Notify message (modeld → compositor): `Session { principal: u32, name: String }`.
- [ ] **Step 1:** Failing round-trip tests `new_requests_round_trip`, `login_messages_round_trip`, `control_bind_login_round_trip`, and the decoder fuzz test extended to new tags.
- [ ] **Step 2:** Run → fail. **Step 3:** Implement with new tags after the highest existing. **Step 4:** Run `cargo test -p mbos-model --lib` → pass. **Step 5:** Commit `proto: account, share and login messages`.

### Task 3: modeld enforcement and handlers

**Files:** Modify `arm64/mbos/user/modeld/src/main.rs`; `arm64/mbos/client/src/lib.rs` (wrappers `share`, `unshare`, `shares`, `accounts`, `add_account`, `change_password`, `who_am_i`, `Control::bind_login(login: Channel, notify: Channel)`, `Control::logout(principal)`); `arm64/mbos/user/mbos-test/src/main.rs`.

**Interfaces:**
- Consumes Task 1 `Store::can`, Task 2 messages.
- `may()`: after current checks, `self.store.can(principal, id, op == Write)`; governance channels too (C6: propose needs write, review/approve read).
- Replies omit `Value::Reference` properties whose target `!may(Read)` in `ReadProperties`, `AsOf` (links), history; `WriteProperties`/`BindSchema` merge omitted entries back unless the request names the key (C3).
- `Usage` admin-only when accounts exist; `Backup`/`RestoreBackup` refused with `Denied` when `acl.accounts.len() > 1`.
- Login channel: `Conn` gets `kind: Client | Login { notify: Channel }`; handles Login (verify, delay, records `Login`/`LoginFailed` stamped as `SYSTEM`, on success writes `Session` to notify), FirstAccount (only when no accounts; creates principal 1000 admin, then as Login). `Control::Logout` records `Logout` and revokes.
- [ ] **Step 1:** Failing guest tests in `mbos-test` (new fn `persons(t, ctl)` run from `first`): `private_by_default`, `read_share`, `edit_share`, `unshare_stops_notices`, `search_hides_private`, `hidden_link_omitted`, `edit_keeps_hidden_links`, `admin_cannot_read_private`, `backup_refused_with_two_accounts`, `usage_admin_only`, `login_wrong_password_same_as_unknown_name`, `login_delay`, `login_delay_survives_restart` (kill modeld via the existing restart helper), `first_account_once`, `only_compositor_binds_login` (a client channel sending `Login` gets `Malformed`), `governance_needs_share`.
- [ ] **Step 2:** Stage and build: `bash arm64/stage.sh` then `cargo xtask build` (PATH with `~/.cargo/bin` first) → compile errors on missing APIs.
- [ ] **Step 3:** Implement. **Step 4:** `python3 arm64/model-test.py "$STAGE"` → `MBOS MODEL ACCEPTANCE PASS` with the new checks; existing checks unchanged (existing tests run on a journal with no accounts, so `can` allows all). **Step 5:** Commit `modeld: per-object ACL, login channel, account requests`.

### Task 4: Login app and compositor session

**Files:** Create `arm64/mbos/user/login/{Cargo.toml,src/main.rs}`; modify `arm64/patches/0001-mbos-model-service.patch` (compositor: `caps::LOGIN`, session principal instead of `DESKTOP_USER`, start `/bin/login` when no session, launcher disabled without a session, "Log out" in the power menu → close session clients, `Control::logout`, back to login; apps.conf line `Login, lock, /bin/login, login` hidden from the launcher).

**Interfaces:**
- Consumes Task 3 `Control::bind_login`, notify `Session`.
- `/bin/login`: full-screen window; if `State.has_accounts == false` shows "Create the administrator account" (name, password, repeat); else name + password; Enter submits; shows "Wrong name or password" or "Too many attempts, wait N s"; exits after `Ok`.
- [ ] **Step 1:** Failing e2e: extend `arm64/mbos/xtask/e2e_mbos.rs` with phase `mbos-persons`: fresh disk → create admin "Daniele" → desktop appears → screenshot `persons-01-admin`.
- [ ] **Step 2:** Run `cargo xtask e2e --only mbos-persons --release --tcg --no-net` → fails (no login screen).
- [ ] **Step 3:** Implement. **Step 4:** Run → pass; inspect screenshot. Existing `e2e --only mbos` updated to log in first (fixture password). **Step 5:** Commit `login app and compositor sessions`.

### Task 5: Documents — Share, people, password

**Files:** Modify `arm64/mbos/user/objects/src/main.rs`.

- Menu "Share…" (Ctrl+Shift+S) on the selected object, owner only: person list from `Accounts` minus self, Can read / Can edit, Share, Remove per existing share (`Shares`), reason field (Note before Share). Details shows "Owner: X" and "Shared with: …" (owner only).
- Menu "People": "Add person…" (admin), "Change password…".
- Backup/restore menu items show "Not available while several people use this computer" when refused.
- Text in the Share dialog: "Files in Home are visible to everyone."
- [ ] **Step 1:** Failing e2e phase continuation: admin adds "Laura", shares "Decisioni cucina" read-only, logs out; Laura logs in; screenshot `persons-02-laura-list` shows only Decisioni and the guide; opening Thread on it; edit refused; screenshot `persons-03-thread`.
- [ ] **Step 2:** Run → fail. **Step 3:** Implement. **Step 4:** Run → pass; inspect screenshots. **Step 5:** Commit `Documents: share, people and password dialogs`.

### Task 6: Docs, ADR, CI evidence

**Files:** Create `docs/adr/0027-arm64-persons-and-acl.md`; modify `docs/THREAT_MODEL.md` (new TA rows, residuals C1/C2, R1), `docs/USAGE.md`, built-in guide `arm64/mbos/assets/share/mbos/guide/*` (a "Persone e condivisione" page), `docs/ROADMAP.md`, `.github/workflows/arm64.yml` (run `mbos-persons` phase, keep artifacts).
- [ ] **Step 1:** Write docs. **Step 2:** Docs gate and rustfmt gate locally → OK. **Step 3:** Commit, push, PR; CI green; independent review (trust boundary); fix pass; ROADMAP evidence after green.

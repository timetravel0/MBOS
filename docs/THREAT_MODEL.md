# MBOS threat model — ARM64

Required by [ADR-0012](adr/0012-secure-model-native-os.md) and [SECURITY](SECURITY.md). It
defines which adversaries the system must resist, so that negative tests target real
capabilities rather than what is already known to be blocked. Milestone status lives only in
the [ROADMAP](ROADMAP.md); this file states controls and gaps.

Update this file in the same change whenever a trust boundary, adversary capability or control
changes.

Scope: the ARM64 desktop on pinned vibeOS: kernel, launcher, `modeld`, its journal under
`/data/.model`, and applications talking to `modeld` over channels. Trusted: the kernel, the
launcher's grant table (`apps.conf`), the person at the console, and everything outside the
guest: the host, QEMU, the hardware, the build host and its toolchain. Anyone with the host
can read and change the disk image (the acceptance tests themselves write `/.model/journal`
through `cargo xtask disk put`). The threat model of the
removed Linux profile (ADR-0026) is in this file at tag `linux-final`.

## Trust boundaries, controls and tests

Decision and controls in [ADR-0021](adr/0021-arm64-model-service.md), evidence in the ROADMAP.

| ID | Boundary | Crossing | Control | Negative test |
|---|---|---|---|---|
| TA-1 | Any process ↔ journal file | path syscalls under `/data` | kernel refuses every path into `/data/.model` (normalised), listings hide it; only `MODEL_STORE_OPEN` with `rights::MODEL_STORE` opens it, handle not duplicable/transferable/mappable | `mbos-test first`: open/stat/create/mkdir/unlink/rename/rmdir variants refused, `MODEL_STORE_OPEN` without the right refused |
| TA-2 | Session, apps ↔ store authority | handle inheritance | only `/bin/modeld` gets `MODEL_STORE`; session root and console lack it (compile-time assertions) | upstream suite + `mbos-test` |
| TA-3 | App ↔ modeld | client channel bound by the launcher | identity from the channel, never the message; no handles accepted; principal 0 refused; generation-based revocation closes channels; per-principal and global channel quotas | forged control on a client channel, revoked channel, quota, read-only principal, unauthorized editor (`e2e --only mbos`) |
| TA-4 | modeld ↔ disk | append + sync | hash-chained frames; only an interrupted last append is dropped; damage fails closed; journal bounded (64 MiB) | damaged-journal boot, three power cuts |
| TA-5 | App ↔ whole journal (backup, restore) | `Backup`, `RestoreBackup` on a client channel | only channels bound with the `backup` grant (`apps.conf`, Documents only; with write), never handed on by `Delegate`; restore reads the file through one bounded handle and replays it completely to the chain head the user confirmed before replacing the journal, then modeld stops and init restarts it; allowed on a damaged journal (the way back); Documents asks first and backs up the current state (asks again if it cannot) | `mbos-test first`: backup and restore refused without the grant and on a delegated channel, truncated/foreign/missing backups and another head refused with nothing changed, restore then restart; `mbos-test damaged`: restore over a damaged journal; `e2e --only mbos` recovery (kill, reopen, restore) |
| TA-6 | App ↔ store, read-only viewer (Thread) | `DelegateRead` on a client channel ([ADR-0025](adr/0025-arm64-read-only-delegation.md)) | Thread reads what Documents reads; a broad channel reads everything until the durable ACL (P0); unchanged residual. The channel is unscoped on the caller's principal and grant generation with `write` and `backup` cleared, so `may()` refuses every write, type, import, restore, preview and write-restoring delegation; refused to object-scoped, governance and revoked callers; revocation and channel quotas apply as to any channel | `mbos-test first`: every write refused, reads work, cannot regain write, scoped editor cannot widen, change notices received, `thread_target_revoked` |

Open on ARM64 (ADR-0021): reply-budget exhaustion by a granted app, no per-principal quota
(the journal bound is global), principal-wide authorization, open apps not reconnected after
modeld restarts, planted journal from an unpatched kernel, backups as plain unencrypted
and unsigned files (a restore trusts the backup's records, principals included, once the user
confirms; the restore path is opened with modeld's own file access, so its answers reveal
whether a file exists), no encryption at rest. Also open, carried over from the removed Linux
threat model because they hold equally for the ARM64 disk and image: a full rewrite of the
journal with recomputed digests is undetected without a head kept elsewhere, and records are
not signed (was T-17); rolling the disk back to an older valid copy silently loses
acknowledged history (T-18, R-024); no secure boot, signed image or anti-rollback (T-20,
R-024, R-027); no SBOM, dependency review or signed release, the pinned upstream and
toolchain are trusted (T-21, R-027).

ARM64 object channel attenuation: the trusted service stores the scope per connection, not in client requests. A delegated object channel cannot widen its scope or write right, including legacy redelegation; backup authority is stripped. List/search, notifications and graph endpoints use the same scope check. Trusted launcher bindings remain principal-wide, and revocation remains principal-wide. No persistent ACL or per-object revocation claim. Preview head and timing are possible global-state side channels; do not expose global preview digests to restricted clients.

Governed text path: only trusted control handles assign governance roles; role channels cannot direct-write or delegate. Approval requires a distinct principal, exact candidate digest and unchanged journal head, and consumes pending state. The durable frame includes proposer, approver, reason and baseline. This does not establish distinct human identities, force legacy broad writers to seek approval, or persist rejected/pending proposals. A trusted launcher must not give an AI broad write or approval authority. No untrusted external service receives control handles.

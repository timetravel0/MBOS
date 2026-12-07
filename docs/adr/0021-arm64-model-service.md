# ADR-0021: ARM64 authoritative model service and protected journal

Status: accepted (arm64-native). Context: [ARM64_INTEGRATION](../ARM64_INTEGRATION.md) step A2.

## Decision

1. **Protected storage is a kernel guard, not a policy in the VFS.** The pinned vibeOS
   VFS has no permissions; its secret store already refuses every path into
   `/data/.secrets` (normalized, longest-mount match, before lookup) and hides it from
   listings. The MBOS patch reuses that same check for a second directory,
   `/data/.model` (`vibe_abi::fs::PROTECTED_DIRS`), and adds one syscall,
   `MODEL_STORE_OPEN` (86), that needs a resource handle with a new right,
   `rights::MODEL_STORE` (not implied by `MANAGE`, separate from `SECRETS`). It opens
   or creates the single file `/data/.model/journal` and returns a `File` handle with
   `READ | WRITE | WAIT` only: it can be neither duplicated, transferred nor mapped.
   The kernel knows nothing of the journal's format.

   Alternatives rejected: storing the journal in the secret store (4 KiB records,
   whole-record replace, and it would give the model service the agent's API-key
   authority); a directory-handle (`openat`) model (a larger kernel change for one
   client); semantic checks in the kernel (the model belongs in a userspace service).

2. **One authoritative service, `/bin/modeld`.** init starts it before any session
   with a resource reduced to `BASIC | MODEL_STORE` (used once, then closed) and the
   service end of a control channel. No other process ever receives `MODEL_STORE`: the
   session's root duplicate is `SESSION_ROOT_RIGHTS` (root minus `MODEL_STORE`), the
   console's and the test suite's lists never had it (compile-time assertions).

3. **Client identity comes from handles, never from messages or names.** The service is
   not in the name registry (a name there is first-come, so it is not authentication).
   init keeps the launcher end of the control channel and lends duplicates (exactly
   `BASIC | READ | WRITE`) to the desktop session and to a `run=` program. A launcher
   binds a fresh channel to a principal (`Control::Bind`) and hands the client end
   (`TRANSFER | READ | WRITE | WAIT`, not copyable) to the app. The service maps each
   channel to `(principal, grant generation)`; no request carries an identity.
   Revocation bumps the principal's generation: every older channel fails from its
   next request (`capability::permits`, the Linux broker's own predicate).

4. **The semantic engine is one portable crate, `mbos-model`.** Identity, immutable
   revisions, restore, authorization (`next_revision`), journal framing and recovery and
   the wire protocol are pure `no_std` code, host-tested in the staged workspace and
   linked unchanged into `modeld` and clients. It replaces the earlier standalone
   `model-core.rs` and the ephemeral IPC probe.

5. **Journal:** append-only frames, each `length | header check | SHA-256 chain digest |
   record`. A commit is acknowledged only after the append is synced; the in-memory
   store changes only after that. Recovery drops exactly an interrupted last append
   (incomplete frame, zero-filled tail, bad digest on a frame ending the file) and
   reports it; any other inconsistency makes the service refuse every request rather
   than serve or repair a silently altered history.

6. **Reproducible upstream changes.** vibeOS changes live in `arm64/patches/*.patch`
   applied by `arm64/stage.sh` to a disposable worktree of the pinned submodule; MBOS
   crates are copied in (`arm64/mbos/`). The submodule itself stays clean and verified.

7. **Organizing is attributes, not new objects.** Rename, collection (one label per
   object) and Trash are `Change::Set` records: they keep identity and text history, the
   last one wins, and a trashed object is only hidden from ordinary views (nothing is
   deleted). Search is a derived answer of the service (name or current text, any case)
   over the objects the caller may read; it scans linearly, no index is kept.

8. **The built-in guide is ordinary journal content.** On the first start (empty
   journal) modeld commits the files of `/share/mbos/guide` (system image, from
   `arm64/mbos/assets/`) as documents of `mbos_model::SYSTEM` in the collection "Guida".
   The files are never read again: the journal stays the only source of truth, and the
   user may edit, trash or restore guide documents like any other. `SYSTEM` cannot be
   bound to a channel. A crash during that first start leaves the guide partial: it is
   not resumed once the journal holds records.

9. **Replies fit one message.** A listing keeps the newest entries that fit in
   `proto::MAX_REPLY` (60 KiB, under the kernel's 64 KiB message limit); a reply that
   did not fit would close the caller's channel. With very many documents the oldest
   are not listed (filtering by place happens in the app, after that cut).
10. **Long texts travel in parts.** A document holds up to 1 MiB of text; one message
   carries at most `proto::CHUNK` (48 KiB), cut at character boundaries. A read names a
   byte offset into an immutable revision, so the parts always fit together. A long
   write sends `Append` parts that the following `Create` or `Write` completes and
   commits as one record; any other request (or a refusal) drops them, so a crashed or
   misbehaving client leaves nothing half-written. Each part names the bytes before it
   (0 starts again; any other mismatch drops the parts), and the client checks every
   `Staged` length: a part whose reply timed out cannot slip into a later save (found
   by the independent review). Parts held for all channels together
   are bounded (8 MiB, `Exhausted`); a text over 1 MiB is `Malformed`, as before.
   `mbos_client::Client::{read, create, write}` hide the parts from apps.
11. **The service survives itself; work survives the service.** init restarts modeld
   whenever it stops: at once after a restore (exit 0), else 0.25 s doubling with each
   stop in the last minute up to 32 s, never given up (giving up would let an app that
   may end processes take the store away until the next boot); exit 2, no store to serve
   (no data disk), is not restarted. init keeps the service end of the control channel, so the
   channel and every launcher's end outlive any one modeld and binds sent meanwhile wait
   in its queue; client channels close, so open apps say so and are opened again (the
   Editor keeps unsaved text). The journal is bounded (`MAX_JOURNAL`, 64 MiB: replay holds
   it and every revision in memory); a commit past it is `Exhausted`, and Documents shows
   the room used. A **backup** grant (`apps.conf` `backup`, Documents only; bound with
   write; never handed on by `Delegate`, so an Editor that Documents opens lacks it) reads
   the whole journal in parts (`Backup{offset}`: append-only, so parts cut at the first
   reply's length fit together) and restores a backup (`RestoreBackup{path, head}`): modeld
   reads the file through one handle (at most `MAX_JOURNAL`), replays it completely (no
   torn tail) to exactly the chain head Documents showed the user (a file swapped after
   the confirmation is refused), replaces the journal, then stops so init starts it from
   the restored journal. A restore is accepted on a journal the service refuses to serve
   (damage, a cut during an earlier restore): it is the way back. Documents checks a
   backup the same way before writing it (atomically) and before asking, backs up the
   current state first, and asks again before restoring if that backup fails (a damaged
   journal, a full disk). A backup's records are trusted as written (their principals
   included): restoring is a user decision behind a confirmation, like planting a journal.

## Consequences and limits

Independent review of the first increment (findings fixed): the service serves at most
`WAIT_MANY_MAX - 1` channels, 16 per principal, and only channels carrying
`READ | WRITE | WAIT`; a failed wait stops it instead of spinning; write access belongs
to each channel (a later bind of the same principal does not change it); revocation
refuses the principal's channels (H3: they keep their slots until the client closes them,
see below); a zeroed frame header is a torn tail only when what
follows fits in one append, otherwise the journal is damaged; an append whose undo also
failed is reported as "outcome unknown" and the service refuses further requests.

Open findings, accepted for this slice and tracked for the next:

- H3 (IPC resource isolation). Kernel: a 64 KiB unread-byte budget per recipient
  endpoint, payload and transferred handles included, beside the 64-message queue cap and
  the writer's 4 MiB process budget. A full endpoint clears the writer's `WRITABLE` and
  returns `SHOULD_WAIT`; dequeue or endpoint destruction releases the charge. An empty
  endpoint accepts any message the ABI allows, so no valid message is refused (the first
  version returned `LIMIT` for 64 KiB of data plus a handle).
  modeld: replies stay charged to modeld until read or until the client end closes, also
  after modeld drops its end. Dropping stalled or revoked channels at once therefore let a
  principal pin 64 KiB per cycle (stall, get dropped, delegate again) until modeld's budget
  was gone. Now a reply that does not fit becomes the channel's one pending reply, the
  channel is not read until it is queued (the client reads again) or the client closes it,
  and stalled and revoked channels keep their principal's slots until then. Every queued
  reply therefore sits behind a server end in modeld's table: at most 63 × 64 KiB
  = 4,032 KiB, under the 4 MiB budget (checked at compile time), plus one pending reply
  per channel in modeld's memory. `Changed` notices are best effort: dropped when they do
  not fit or a reply is pending. Residual: a revoked app that keeps its channels open
  keeps up to 16 slots and 1 MiB of modeld's budget, and a re-grant to the same principal
  shares those 16 slots until it closes them; a write failing with an error other than
  `SHOULD_WAIT` (a closed client, `NO_MEMORY` when the kernel's global budget is gone)
  still drops the channel.
- Documents hold at most 1 MiB of text (decision 10); larger files are refused at import.
  The 32 KiB limit of the first slice was the first one met in real use (a 40 KB thesis
  chapter). A granted app can hold up to 1 MiB of parts per channel, 8 MiB in all.
- Plain UTF-8 text only: no formatting, images or attachments.
- Parts held for unfinished writes are bounded per channel (1 MiB) and in all (8 MiB)
  but not per principal, and they stay until that channel's next request: a granted app
  holding 8 channels' parts makes other apps' saves over 48 KiB fail with `Exhausted`.
  Same class as the reply budget above (a granted app can deny service to others).
- Replay treats a zeroed header as an interrupted append when what follows fits in one
  append. With 1 MiB texts that window grew from about 32 KiB to about 1 MiB: damage
  that zeroes a header near the end would drop the records after it as torn (logged,
  not silent, but final). Self-locating frames would let replay tell the two apart.
- The Editor re-reads a document's first part (up to 48 KiB) to follow a rename; a
  name-only request would be cheaper.
- No per-principal quota: a granted app can fill the journal (64 MiB) and then every
  app's changes are refused until a backup from before is restored; history is never
  compacted. The QEMU data disk defaults to 64 MiB, so a full journal plus its backups
  does not fit: the disk fills first (a failed append is refused, nothing committed).
- A cut while a restore writes the journal can leave a prefix of the backup (replayed as
  such) or a damaged journal (refused): either way the restore can be repeated from the
  file. A disk that fills during the rewrite leaves a prefix, replayed after the restart
  as a torn tail; Documents only says the restore failed. Atomic replacement needs a
  kernel-side staging file and rename.
- A restore holds the live store, the file and the replayed copy: about three journals
  (192 MiB at the limit; the QEMU guest has 512 MiB). A verify-only replay would halve it.
- A restore or a start of a large journal can outlast a client's 10 s timeout; Documents
  then says the store did not answer in time while the restore may still complete.
- modeld opens the restore path with its own file access: its answers (`NotFound`,
  `Exhausted`, `Malformed`) tell a granted app whether a file exists and roughly its size.
- Open apps are not reconnected after a restart; while modeld is starting, their calls
  wait up to the 10 s timeout.
- Backups are plain files under `/data/home/Backups` (any program can read them, as any
  document export): no encryption, no signature; copying one off the machine is manual.
- Authorization is principal-wide: any `model` app (and any process it moves its channel
  to) reads and writes every document of the desktop user. Per-object policy objects are
  later work.
- An app with the `process` capability (System Monitor) can terminate modeld; init
  restarts it, but open apps must be opened again (no reconnection).
- A journal planted on the disk while an unpatched kernel ran is accepted (its chain has no
  key; see the last item below).

- Grants are asserted by the launcher per app (`apps.conf` capability), held in the
  service's memory, not yet a policy object in the journal. Principals are numbers.
- An app can move (not copy) its client channel to a child; that child then acts as
  the same principal, as a proxy could. There is no per-process identity below that.
- The whole journal is read at start and every revision is kept in memory: fine for the
  first slices (documents ≤ 1 MiB), not for large stores.
- Not protected, as for the secret store: the disk image on the host (no encryption at
  rest), old copy-on-write blocks, and a kernel without this patch booted on the disk.
  The hash chain detects partial tampering, not a full rewrite with recomputed digests.

Stabilization H1: staged text is now subject to an additional 2 MiB per-principal retained capacity cap; malformed messages release capacity. Revision projection has a conservative 96 MiB payload budget to stop small semantic records cloning huge texts until OOM; this is not an exact heap bound and may refuse older oversized journals. Scoped restore cannot modify semantic properties or schema binding. These changes mitigate specific risks; reply queues, atomic restore and durable policy remain open. See ROADMAP for acceptance evidence.

H2a: immutable text allocations are shared across metadata-only revisions in memory; the journal remains unchanged and the projection budget charges new text allocations rather than shared payloads. Properties/schema still clone; the budget remains an estimate. Atomic restore is still open.

H2b supersedes the in-place restore decision: modeld retains a nonduplicable MODEL_STORE resource (TRANSFER is required for spawn), stages a protected sibling journal.next, syncs/closes it and atomically renames it over journal via syscall 86 mode 2. A staging failure cannot truncate the live journal; after publication attempt modeld restarts (sync failure means outcome unknown). Old active inode is not used again. Dedicated power-cut acceptance is still required; do not claim verified atomic restore yet.

H2c: normal protected journal open discards an abandoned journal.next rather than ever promoting it. Restore writes bounded chunks and logs staging, durable staging, publish and rename milestones. Host tests cut QEMU at these markers and acknowledgement, compare exact on-disk old/new bytes before recovery and check service replay afterward. Markers do not suspend execution; scheduling may shift the precise cut point. Verification pending.

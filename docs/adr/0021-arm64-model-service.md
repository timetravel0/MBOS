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

## Consequences and limits

Independent review of the first increment (findings fixed): the service serves at most
`WAIT_MANY_MAX - 1` channels, 16 per principal, and only channels carrying
`READ | WRITE | WAIT`; a failed wait stops it instead of spinning; write access belongs
to each channel (a later bind of the same principal does not change it); revocation
closes the principal's channels; a zeroed frame header is a torn tail only when what
follows fits in one append, otherwise the journal is damaged; an append whose undo also
failed is reported as "outcome unknown" and the service refuses further requests.

Open findings, accepted for this slice and tracked for the next:

- Replies are charged to modeld's 4 MiB channel budget. A granted app that sends requests
  without reading the replies can exhaust it, and replies to other clients then fail
  (their channels are closed). Per-connection flow control needs a queue-depth signal or a
  per-reply credit in the protocol.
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
- No byte or revision quota: a granted app can grow the journal until memory or disk runs
  out (replay at start needs the whole journal in memory). With 1 MiB texts each save can
  add up to 1 MiB, 32 times the first slice's rate.
- Authorization is principal-wide: any `model` app (and any process it moves its channel
  to) reads and writes every document of the desktop user. Per-object policy objects are
  later work.
- An app with the `process` capability (System Monitor) can terminate modeld, which init
  does not restart.
- A journal planted on the disk while an unpatched kernel ran is accepted (its chain has no
  key; see the last item below).

- Grants are asserted by the launcher per app (`apps.conf` capability), held in the
  service's memory, not yet a policy object in the journal. Principals are numbers.
- An app can move (not copy) its client channel to a child; that child then acts as
  the same principal, as a proxy could. There is no per-process identity below that.
- The whole journal is read at start and every revision is kept in memory: fine for the
  first slices (documents ≤ 1 MiB), not for large stores.
- If modeld exits it is not restarted (the control channel is init's; a restart would
  need re-binding every app). Documented gap.
- Not protected, as for the secret store: the disk image on the host (no encryption at
  rest), old copy-on-write blocks, and a kernel without this patch booted on the disk.
  The hash chain detects partial tampering, not a full rewrite with recomputed digests.

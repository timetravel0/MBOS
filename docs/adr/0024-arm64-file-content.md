# ADR-0024: Files of any kind as ARM64 model objects

Status: accepted (arm64-native, applications step 7). Context:
[applications design](../superpowers/specs/2026-12-08-asot-applications-design.md) step 7,
owner decision D3 (stored and exported only, no viewer).

## Decision

1. **Journal format**: one new record kind, `Change::Bytes { id, base, name, data }`
   (tag 8). `base` 0 creates object `id` (the next identity) named `name`; otherwise it is
   the revision of `id` after `base`, with `name` empty. `data` is at most `MAX_TEXT`
   (1 MiB), the same bound as text, so `journal::MAX_BODY` is unchanged and a record is
   written and torn as a whole: after a power cut a file revision is either absent or
   complete (host test `file_content_is_created_revised_restored_and_replayed_without_copies`).
2. **Projection memory**: a revision holds `data: Option<Rc<Vec<u8>>>`. Revisions that keep
   the content (fields, types, restores) share it; it is never copied per revision. The
   content is charged to the projection budget once per record, like text. A file
   revision's text is empty; a later text revision replaces the content.
3. **Requests**: `AppendBytes { offset, data }` stages parts exactly like `Append` (the same
   per-channel and per-principal draft limits; the draft is bytes, and `Create`/`Write`
   refuse staged parts that are not UTF-8); `PutBytes { id, base, name }` commits them;
   `ReadBytes { id, rev, offset }` reads one part. Listing entries mark files
   (`Entry::is_file`).
4. **Who may**: storing a file goes through `write_check` like `Create`/`Write`, broad
   channels only: an object-scoped channel (the Editor) is refused. Reading needs `may(Read)`.
   An import's source is recorded as `import:<file name>` (ADR-0022), also when it is a new
   revision of an existing document.
5. **Desktop**: Documents imports any file: UTF-8 text stays text, anything else is kept as
   it is. Ctrl+Shift+I imports a file as the next revision of the selected document (same
   identity; pins to earlier revisions are unchanged). Export writes the bytes back. A file
   is not opened (D3): its preview names its size.

## Consequences

- A 1 MiB file costs up to 1 MiB of memory in `modeld` per distinct content, and journal
  space per revision; the 64 MiB journal limit refuses further imports clearly
  (`Exhausted`, "the journal is full").
- No content type is recorded; the name (with its extension) is what identifies the kind.
- Residual: search does not look inside files.

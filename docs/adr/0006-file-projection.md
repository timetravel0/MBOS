# ADR-0006 — Read-only file projection (`render`)

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: implemented (branch `asot-core`, step 4).

Context: Manifesto principle 5 says "models are the primary interface; files are a representation". Existing editors, scripts and agents work on files. To be useful as an operating environment, MBOS must expose the model through files without making files the source of truth.

Options considered:
1. A live FUSE filesystem (read/write). Most faithful, but needs macFUSE or libfuse, a daemon and write-back semantics, and it does not fit the BusyBox appliance today.
2. A static, read-only render to a directory. No new dependencies, works on host and appliance, and is enough to test whether file consumers benefit.

Decision: option 2, `render DIR [BASELINE]`.
- `DIR` must not exist; MBOS never overwrites. The view is built in a hidden sibling directory and renamed at the end; on error the partial directory is removed.
- Data objects become `<id>.json` (the payload). Documents become `<id>.md`: the text followed by one line per reference, `` - `target.field` = value (revision N) ``, resolved as `resolve` would.
- `.mbos-manifest.json` records the journal `head` and, for each file, its object ID, revision, kind, authority and the digest of the journal record that produced it. A consumer can therefore trace any file back to an exact, verifiable revision.
- With `BASELINE`, the frozen revisions of that baseline are rendered.
- Object IDs are now restricted to 1-128 characters from `A-Z a-z 0-9 . _ -`, not starting with `.` (validated in `apply`, so on writes and on replay). This prevents path traversal through IDs and keeps the manifest name free.

Limits: the view is a snapshot, not live, and edits to the files are ignored. Write-back must go through `put`. The v0.1.3 candidate reads all objects and journal head within one SQLite read transaction; concurrent commits cannot mix revisions in the same view. The head identifies the render snapshot, even for a historical baseline. Atomic rename is not a crash-durability guarantee. Next step: a FUSE mount once file-based workflows prove useful (see roadmap).

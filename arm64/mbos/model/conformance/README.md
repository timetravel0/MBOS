# Shared host / ARM64 conformance vectors

`vectors.txt` in this directory is one scenario file executed against
both model implementations, so a semantic change that lands on only one
side fails a test instead of drifting silently:

- Host: `tests/conformance.rs` at the repository root runs it against
  the SQLite `Store` (`src/lib.rs`) in the normal `cargo test`.
- ARM64: the `cfg(test)` `conformance` module in this crate runs it
  against the `no_std` model `Store`. It is a `--lib` test on purpose:
  the staged-workspace CI job runs `cargo test -p mbos-model --lib`, and
  `arm64/stage.sh` copies this whole crate (including `conformance/`)
  into the staged tree. The vectors live under `arm64/**`, so the ARM64
  workflow path filter triggers on changes to them; host CI runs on
  every push and pull request.

No workflow change is needed for either runner.

## Semantic surface covered

The abstract object is a named text with immutable revisions and at
most one reference to another object. On the host that maps to a
`document` object whose payload is `{"text": ..., "refs": [...]}` with
one `text`-field reference; on ARM64 to a document object whose `link`
property is a typed `Reference`. Operations:

- `create`, `revise` with an expected-revision precondition
  (optimistic concurrency: stale and future bases conflict),
  duplicate create and revise/restore of missing objects rejected;
- `restore` of an earlier revision as a new revision, including the
  reference that revision carried;
- live and pinned references: resolution follows the latest revision
  for live, the exact revision for pinned; dangling targets and
  dangling pins are rejected and change nothing; self and cycle
  references resolve one hop;
- `impact`: transitive dependents through live references only, pinned
  references never propagate;
- `snapshot` / `resolve-at`: host baseline manifest versus ARM64
  journal-head replay (`replay_at`) resolving as of the snapshot;
- `replay`: rebuilding from the journal reproduces the live state
  (host `verify` plus replay into a fresh store; ARM64 journal replay
  equality);
- `tamper`: corrupting an early journal record is refused on
  verification/replay on both sides (hash chain), never repaired
  silently;
- a generated deterministic sequence (seed 20261212, 240 operations
  over six objects, expectations from an independent oracle at
  generation time) mixing all of the above, including rejected stale
  writes, dangling pins and invalid restores.

Outcomes are compared as observable results: accepted with the new
revision, resolved text and revision, impact set, or rejected with an
error class (`conflict`, `notfound`, `denied`) where the classes are
comparable. `err rejected` matches any error class where they are not.
Impact sets are compared sorted: the host returns IDs in order, ARM64
returns breadth-first by distance; the set is the shared semantics,
the order is not.

## Documented divergences

Per-side expectations (`host:... arm64:...`) encode differences that
are deliberate design, not bugs. Each is a named scenario in
`vectors.txt`:

1. **Authority at store level.** The host `Store` enforces object
   authority inside `apply`: only the creator (or a transferee, or a
   policy grantee) may write. The ARM64 model store deliberately
   leaves read/write policy to its caller (`modeld` grants; see
   `semantic::validate`), so at store level any principal may revise.
   The conformance suite tests the store layer, so this shows up as a
   divergence; it is not evidence that the ARM64 service is
   unauthenticated.
2. **Upsert versus create/revise.** Host `put` with `expected = 0`
   creates a missing object; ARM64 separates `Create` from `Revise`,
   so revising a missing object is `NotFound`.
3. **Impact of an unknown object.** Host returns the empty set; ARM64
   `graph::impact` returns `NotFound`.
4. **Pin to revision 0.** Invalid on the host; in the ARM64
   `Reference` encoding revision 0 means live.
5. **Authority transfer** is host-only at store level; the ARM64
   runner reports `unsupported`.
6. **Restore of revision 0** is rejected on the host; on ARM64
   `restored_from = 0` is the sentinel for an ordinary revise, so the
   operation is not expressible and the runner reports `unsupported`.

Not covered, because they have no counterpart on the other side:
host kinds and schema/ontology validation, baselines as journal
records, policy grants, document templates; ARM64 schemas and
bindings, typed properties beyond references, collections/trash,
stamps, approved text, byte objects, torn-tail journal recovery
(covered by the ARM64 journal tests). Identity rules also differ by
design (host string IDs, ARM64 sequential numeric IDs with display
names) and are not asserted here.

## Adding vectors

Add lines to `vectors.txt`; both runners pick them up. Keep texts
single tokens. If a new line fails on one side, decide whether it is a
bug to fix, a deliberate divergence to encode per-side with a comment,
or a wrong expectation — do not weaken an assertion to make it pass.
Regenerate the generated sequence only with a reviewed oracle change.

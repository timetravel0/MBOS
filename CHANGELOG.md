# Changelog

Work on branch `asot-core`, following the review of v0.1 (journal, refs, authority, integrity, projection). Each step is one commit with its tests and documentation.

## Step 1 — Journal as single source of truth, first-class references
- `journal` is authoritative; `revisions`, `refs`, `baselines` are projections rebuilt by `replay` ([ADR-0003](docs/adr/0003-journal-source-of-truth.md)).
- One `apply` function validates and applies a record for both writes and replay.
- New `refs` table indexed by target; `impact` is a recursive SQL query, safe on cycles.
- Removed: redundant `events` table and the per-open legacy migration.
- Schema version in `PRAGMA user_version` (2); other versions are refused. **Breaking:** recreate older prototype databases.
- Tests: dependency cycle in `identity_and_transitive_impact`, new `refuses_unversioned_database`.

## Step 2 — Per-object authority
- Each object has an authority: the actor that created it ([ADR-0004](docs/adr/0004-object-authority.md)).
- Only the authority may `put`, `restore` or `transfer`; `transfer` hands authority over without changing the payload.
- `history` now returns the full journal records (op, actor, authority, payload) instead of `(rev, actor, payload)` tuples.
- Library API: `put/restore` unchanged; new `transfer`, `authority`; `baseline(name, actor)`.
- CLI: actor from `MBOS_ACTOR` (default `local`); new `transfer ID EXPECTED_REV NEW_AUTHORITY` and `authority ID`.
- Replay rejects journal records written by a non-authority.
- Schema 3. **Breaking:** schema-2 databases are refused.
- Tests: `only_the_authority_may_change_an_object`, `replay_rejects_forged_unauthorized_record`, CLI intruder check.

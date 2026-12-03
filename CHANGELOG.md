# Changelog

Work on branch `asot-core`, following the review of v0.1 (journal, refs, authority, integrity, projection). Each step is one commit with its tests and documentation.

## Step 1 — Journal as single source of truth, first-class references
- `journal` is authoritative; `revisions`, `refs`, `baselines` are projections rebuilt by `replay` ([ADR-0003](docs/adr/0003-journal-source-of-truth.md)).
- One `apply` function validates and applies a record for both writes and replay.
- New `refs` table indexed by target; `impact` is a recursive SQL query, safe on cycles.
- Removed: redundant `events` table and the per-open legacy migration.
- Schema version in `PRAGMA user_version` (2); other versions are refused. **Breaking:** recreate older prototype databases.
- Tests: dependency cycle in `identity_and_transitive_impact`, new `refuses_unversioned_database`.

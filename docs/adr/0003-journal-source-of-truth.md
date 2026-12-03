# ADR-0003 — Journal as the single source of truth

Status: implemented (branch `asot-core`, step 1).

Context: v0.1 wrote every change three times (`revisions`, `events`, `journal`) without stating which one was authoritative. References lived only inside document payloads, so `impact` and the floating-reference guard scanned every document on every write (O(documents)). A legacy migration ran on every `open`.

Decision:
- `journal` is the only authoritative table. `revisions`, `refs` and `baselines` are projections.
- A single function, `apply`, validates a journal record against current projections, appends it and updates projections. Normal writes and `replay` both go through `apply`, so replay re-checks every invariant instead of trusting stored rows.
- References are first-class rows in `refs(src, src_rev, dst, field, pin)`, indexed on `dst`. `impact` is one recursive SQL query; cycles terminate because `UNION` deduplicates.
- `events` and the legacy migration are removed. The schema version is stored in `PRAGMA user_version`; databases with another version are refused instead of migrated.

Consequences: pre-`asot-core` databases cannot be opened; recreate them (prototype data only). The journal record format is unchanged, so step-1 journals replay into step-1 databases. Replaying is O(records) and re-validates everything.

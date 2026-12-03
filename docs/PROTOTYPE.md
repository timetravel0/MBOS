# v0.1 implementation candidate

Run `cargo test` and `cargo run -- demo.db put budget data 0 '{"value":50000}'`.
Create a document:
`cargo run -- demo.db put report document 0 '{"text":"Budget","refs":[{"id":"budget","field":"value","rev":null}]}'`.
Use rev 1 instead of null for a pinned reference. Update with expected revision 1, then use resolve, impact, history, restore and baseline commands. Each invocation reopens durable storage.

SQLite WAL with FULL synchronous commits provides transaction atomicity; a journal record and its projection rows commit together. The journal is authoritative; projections are rebuilt by replay (ADR-0003). SQLite is an interim host storage adapter, not the future kernel format. Self-contained journal records support atomic reconstruction into an empty database. A subprocess exit test checks rollback of an interrupted SQLite transaction. Journal records are hash-chained with SHA-256 (ADR-0005) but not signed. No authenticated authorization, export/import API, or field-level types beyond JSON yet. Databases from earlier prototype schemas are refused (no migration). Baseline captures exact object revisions; resolve DOCUMENT BASELINE resolves floating references against that manifest and pinned references against their explicit revision. Actor is a local label, not authenticated. Do not use for sensitive or production data.

Verification: tests cover the UC-01 document thread, reopening, conflict, invalid reference, restore and baseline creation. CI execution must be checked before claiming verification. R-006/R-007 and R-009 now have replay, interrupted transaction and baseline resolution assertions, pending CI. Physical power-loss durability is not demonstrated.

Core verification: [CI run 5](https://github.com/timetravel0/MBOS/actions/runs/47224812425) passed all five test entries including the subprocess helper and Clippy, at 8bf6b25. Additional acceptance coverage is pending.

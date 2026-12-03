# Requirements and verification matrix

All requirements are proposed; none are verified yet.

| ID | Requirement | Acceptance evidence |
|---|---|---|
| R-001 | Stable object identity | Rename preserves ID |
| R-002 | Typed validated payloads | Invalid payload rejected |
| R-003 | Immutable revisions | Old revision remains readable |
| R-004 | Floating and pinned references | Update affects only floating resolution |
| R-005 | Impact analysis | Transitive dependents returned without duplicates |
| R-006 | Durable transactions | Restart reconstructs committed state |
| R-007 | Atomicity | Interrupted write never exposes partial state |
| R-008 | Optimistic concurrency | Stale expected revision rejected |
| R-009 | Baselines | Manifest resolves exact revisions |
| R-010 | Authorized operations | Unauthorized mutation rejected |
| R-011 | Restore | Restore creates new revision without rewriting history |
| R-012 | Portability | Export/import preserves identities and references |

Each implementation PR references requirement IDs and tests. Release evidence identifies commit and test results.

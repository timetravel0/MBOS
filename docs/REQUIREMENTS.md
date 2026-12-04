# Requirements and verification matrix

Requirements R-001–R-009 and R-011 are v0.1 scope; R-010 and R-012 belong to v0.2 as documented in the roadmap. Verification status is tracked against actual CI runs in the README. Stable IDs are caller-assigned; changing a name stored in payload does not change the ID.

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

## Evidence at 8bf6b25

[CI run 5](https://github.com/timetravel0/MBOS/actions/runs/47224812425): 5 tests passed, Clippy passed. R-002, R-003, R-004, R-006, R-007 (process interruption only), R-008, R-009, R-011 have direct assertions. R-001 and R-005 require expanded acceptance assertions; R-010 and R-012 are planned for v0.2. New acceptance tests are pending verification.

## Branch asot-core

- R-001–R-009, R-011: storage reworked so the journal is authoritative and replay re-validates every record (ADR-0003). Existing tests still pass; `identity_and_transitive_impact` now also covers a dependency cycle.
- R-010 (partial): per-object authority enforced on writes and on replay with declared identities (ADR-0004). Tests: `only_the_authority_may_change_an_object`, `replay_rejects_forged_unauthorized_record`. Authentication remains v0.2.
- Integrity (METAMODEL timestamp and digest; SECURITY journal corruption): hash-chained journal and `verify` (ADR-0005). Test: `journal_hash_chain_detects_tampering`.
- Representation (Manifesto 5): read-only file view with traceable manifest (ADR-0006). Tests: `renders_model_as_files`, `rejects_unsafe_ids`.

## Proposed extended requirements (not yet verified)

| ID | Requirement | Acceptance evidence |
|---|---|---|
| R-013 | Typed bidirectional traceability, revision-aware paths | ASC-02 exact graph oracle and baseline traversal |
| R-014 | Predictive field-sensitive impact, explainable paths | ASC-03 no-mutation simulation and stale-preview rejection |
| R-015 | Mandatory trace coverage and evidence lifecycle | ASC-04 exact missing/failed/stale counts and release gate |
| R-016 | Durable post-commit invalidation and revalidation | ASC-05 restart/idempotence and approval gating |

| R-017 | Versioned ontology registry, schema and relationship governance | ASC-10 ontology reuse/delta validation and ASC-09 portability |
| R-018 | Evidence-linked AI import proposals and identity reconciliation | ASC-10 source anchors, ambiguity/conflict oracle and duplicate detection |
| R-019 | Reviewed atomic, idempotent semantic import | ASC-10 approval, stale-plan rejection, interruption/reimport and faithful/live render |

Scenario IDs refer to Challenge Suite v0.3; see its legacy mapping for earlier IDs.

These are proposed acceptance requirements, not implemented capability claims. Existing generic object-level impact does not satisfy them in full.

## Mandatory cross-cutting OS and security requirements (proposed acceptance gates)

| ID | Requirement | Acceptance evidence |
|---|---|---|
| R-020 | Authenticated principals and least-privilege capabilities | impersonation, unauthorized reads/writes/execution, revoked handles denied |
| R-021 | Complete mediation of governed runtime resources | hostile process cannot bypass broker via filesystem, IPC, network or device |
| R-022 | Policy generation activation and fail-closed revocation | atomic policy update, crash and stale handle checks |
| R-023 | Isolated agent/import execution and explicit data egress | malicious document and unauthorized export fixtures |
| R-024 | Trusted boot/update/checkpoint and recovery | altered image, forged history and rollback rejection within defined trust model |
| R-025 | Model-native resource lifecycle | dependency-aware service change, desired/observed distinction, failure/restart reconciliation |
| R-026 | Authorized projections and graph queries | protected nodes and metadata not disclosed via trace, search, ModelFS or export |
| R-027 | Secure development and supply chain evidence | threat model, negative tests, dependency review, SBOM and signed release |

R-020–027 are release requirements, not implemented claims. They apply across all ASC scenarios; no additional scenario numbering required.

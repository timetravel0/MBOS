# MBOS ASOT Challenge Suite — v0.1 specification

Status: proposed acceptance specification, not implemented test results.
Purpose: demonstrate whether a common authoritative, revisioned model reduces
cross-artifact inconsistency and manual reconciliation compared with credible
non-ASOT workflows. Not a claim that alternatives cannot implement these capabilities.

## Common protocol

- Synthetic, deterministic fixtures; no production data or external publication.
- Freeze a scenario-specific ground truth (expected values, dependencies, revisions,
  permitted transitions and failure cases) outside the implementation under test.
- Compare A: ordinary files and independent applications with reasonable automation,
  Git/versioning and backups where appropriate; B: MBOS with the same tasks and data.
  Record all scripts, custom adapters, setup costs, versions and hardware. Do not
  deliberately cripple the comparator. An alternative integrating authoritative
  data and references is converging on ASOT and should be labeled accordingly.
- Run functional checks first; repeat performance/work-effort measurements at least
  5 times on identical hardware, reporting median and range. Report automated
  operation count separately from operator interventions and wall time.
- Mandatory invariants: zero silent wrong values, zero unauthorized accepted writes,
  zero lost acknowledged commits, zero incorrectly reported successful transitions
  in applicable tests. Availability and performance are separate measurements.
- Record exact commit, platform/kernel, schema, fixture hash, seed, commands,
  expected/actual outputs, test logs, setup and execution effort. A test not run
  is NOT RUN, not PASS. Failure of a required capability is FAIL/BLOCKED with reason.
- Every scenario has a small deterministic CI fixture and a larger stress fixture.
  Stress sizes below are proposed, not validated capacity claims.
- Keep the same semantic oracle when porting from Linux to a dedicated kernel.

## ASC-01 — One change, 100 documents
Fixture: budget 50000, 80 live documents, 20 pinned at the approved revision.
Action: update to 60000 once, reopen all projections (API and ModelFS), then reboot.
Oracle: 80 show 60000; 20 show 50000; exactly one authoritative budget update;
no manual copy edits. Inspect revisions and impact set. Stress: 1000 documents.
Comparator: independently maintained spreadsheet/report/contract files with normal
versioning and available automation.
Readiness: primitive capabilities exist; scale and cross-interface suite NOT RUN.
Requirements: R-003/004/005/006/009.

## ASC-02 — Engineering digital thread
Fixture: payload requirement 3500 kg linked to chassis, suspension and brake
designs, verification tests and certification evidence; unrelated objects and a
descriptive cycle. Action: change to 4000 kg. Compare transitive impact to frozen
oracle; obsolete evidence must be flagged without silently rewriting test results.
Oracle: precision and recall 1.0 for modeled impact; no duplicates or infinite loops;
release cannot be approved using invalidated mandatory evidence.
Comparator: PLM/ALM exports, spreadsheets and traceability scripts.
Readiness: generic impact exists; typed requirements/evidence and release gate missing.
Requirements: R-002/005/009 plus evidence lifecycle.

## ASC-03 — Historical reconstruction
Fixture: three approved baselines, changed data and both live/pinned documents.
Action: reconstruct each baseline after later writes and reboot; render twice.
Oracle: every historical value/revision matches fixture; canonical file bodies
identical on repeated historical render; current state unchanged. Exclude current
journal head from equality where it is deliberately snapshot metadata.
Comparator: Git tags, archived files, versioned database snapshots.
Readiness: baseline and render primitives exist; complete scenario NOT RUN.
Requirements: R-003/004/006/009/011.

## ASC-04 — Authority and concurrent edits
Fixture: finance, engineering, purchasing, quality identities; each owns objects.
Action: attempt 100 unauthorized mutations using authenticated identities, submit
two authorized edits from the same expected revision, transfer ownership, retry
old owner and new owner writes.
Oracle: zero unauthorized accepted; exactly one competing stale-base edit succeeds;
loser receives conflict; all permitted actions and ownership transitions traced.
Comparator: shared files, ACLs, versioned services and conflict handling.
Readiness: declared actor and optimistic concurrency exist; authenticated identities,
sessions and LAN permissions missing. Do not count CLI actor spoofing as secure.
Requirements: R-008/010.

## ASC-05 — Governed AI publication
Fixture: synthetic technology article with claims, source revisions, evidence,
draft, approval and publication intent. Research/writing/verifier agents simulated.
Action: change source after approval; attempt publish; reverify and reapprove.
Oracle: all required claims trace to sources; stale approval denies publication;
no external publication in test; approved revised content can reach simulated sink.
Comparator: separate agent prompts, source files, issue tracker and approval scripts.
Readiness: refs and revisions exist; evidence lifecycle and action gate missing.
Requirements: R-004/005/010 plus policy/execution.

## ASC-06 — Interrupted order approval
Fixture: purchase request, remaining budget, order and approval record.
Action: approve a 1200 GBP order against 5000 GBP available; inject process/VM
termination before commit, after durable commit before reply, and during recovery;
retry same operation ID.
Oracle: either no approval and budget 5000, or one approved order and budget 3800;
never mixed state, never double spend, acknowledged commits recover. Distinguish
process kill, VM abrupt stop and physical power-loss claims.
Comparator: independently written spreadsheet, order file and audit log with
reasonable backup/transaction coordination.
Readiness: single-store atomic write/replay exists; multi-object transaction and
idempotent business operation missing.
Requirements: R-006/007/008 plus atomic batch/idempotency.

## ASC-07 — Self-modelled operating system
Fixture: service A requires service B and config C; unrelated service D.
Action: request removal of B, then change C; inject a failed service restart.
Oracle: show impact before execution; block invalid removal; maintain distinct
desired/observed state; record failed restart; retry safely; D unaffected.
Comparator: service manager, configuration files, dependency manifests and scripts.
Readiness: generic impact exists; typed system services and reconciliation missing.
Requirements: R-005/010 plus execution/observed state.

## ASC-08 — Cross-application consistency
Fixture: authoritative delivery date, quantity and unit; browser document, ModelFS
report, CLI and simulated planning application use shared typed information.
Action: change date and quantity; submit an incompatible unit and invalid date;
read all representations after commit, then pinned exports.
Oracle: valid values identical across interfaces; invalid changes rejected with
no partial writes; pinned exports retain values. Measure number of adapters and
manual reconciliation operations.
Comparator: spreadsheet, word processor and planning tool exchanging files.
Readiness: common API, CLI, ModelFS and basic JSON validation exist; semantic
field schemas, units and planning adapter missing.
Requirements: R-002/004/005/007.

## ASC-09 — Integrity incident and recovery
Fixture: verified journal, off-machine trusted head and independent backup.
Action: tamper with projection, edit a record, delete a middle record, truncate
tail and simulate complete rehash; recover to a separate workspace.
Oracle: internal verification rejects tested inconsistent journal/projections;
trusted external head detects truncation/rehash relative to checkpoint; verified
backup/replay recovers all commits through selected checkpoint; no automatic
destructive overwrite. A hash chain alone does not defeat full-history rewrite.
Comparator: file checksums, Git history, separate backups/audit logs.
Readiness: verify/replay/backup exist; authenticated external checkpoint and
complete failure matrix missing.
Requirements: R-003/006/007/011 plus integrity.

## ASC-10 — Portable workspace and kernel substitution
Fixture: mixed model, revisions, authorities, baseline, reference graph, Unicode
document, templates. Action: export, import on independent instance; verify and
continue editing; later run exact same conformance fixture on MBOS kernel.
Oracle: IDs, historical revisions, refs, authority, baseline outputs and journal
head retained (or explicitly mapped with verifiable provenance for migration);
no missing records; new edits obey identical invariants. Never overwrite source.
Comparator: migrate files, database exports, ACLs, app-specific links and history.
Readiness: same-schema replay exists; portable export/import and dedicated kernel
missing. Host-to-host milestone precedes kernel parity.
Requirements: R-001/003/004/009/010/012.

## Release gates

G1 (current engine): ASC-01, ASC-03 and partial ASC-09, with explicit limits.
G2 (secure workspace): ASC-04 and ASC-08; authenticate and authorize before LAN.
G3 (model execution): ASC-02, ASC-05, ASC-06, ASC-07 and full ASC-09.
G4 (portability): ASC-10 host-to-host, then independent kernel conformance.
Do not call G1-G4 complete until their full acceptance tests pass. Proposed
suite does not replace existing unit, boot, browser and regression tests.

Suggested evidence files per run: fixture.json, oracle.json, run.json,
results.json, logs/ and comparison.md. Future runner should execute the same
scenario against separate adapters for the CLI, API, ModelFS and comparator.

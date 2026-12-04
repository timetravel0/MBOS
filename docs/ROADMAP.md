# MBOS roadmap — single source of plan and status

**This file is the only authoritative source for milestones, exit criteria and status.**
Other documents link here and never restate milestone definitions or status (CI enforces this
for README headings). History belongs in [CHANGELOG](../CHANGELOG.md), decisions in ADRs,
requirement definitions in [REQUIREMENTS](REQUIREMENTS.md), scenarios in the
[ASOT Challenge Suite](ASOT_CHALLENGE_SUITE.md).

Architecture mandate: [ADR-0012](adr/0012-secure-model-native-os.md). Security and OS
differentiation are cross-cutting release gates, not late features. No schedule or performance
guarantees. A status changes only with linked evidence for an exact commit.

Status values: **Done** (all exit criteria have evidence) · **Open** (work started, criteria
missing) · **Not started**.

Last updated at commit `cc470e3` on branch `asot-core` (not yet merged into `master`).
Latest evidence: [verification run 47295895234](https://github.com/timetravel0/MBOS/actions/runs/47295895234)
and [boot run 47295895086](https://github.com/timetravel0/MBOS/actions/runs/47295895086), all steps green.

## Milestones

| Milestone | Scope | Exit criteria | Status | Evidence / missing |
|---|---|---|---|---|
| v0.0.1 | Architecture baseline | Docs, requirement IDs, ADRs | Done | `docs/`, ADR-0001…0002 |
| v0.1–0.2 | Truth Engine, boot appliance, ModelFS, local Workspace | Preserve verified regressions | Done | Latest evidence above: cargo tests, CLI workflow, browser acceptance, boot + persistence, guest API |
| v0.3 RC | Semantic operating environment, provider-neutral AI, import and analysis | Host/guest/browser, deterministic ten-document scenario, agent denial | Open | Done: `acceptance_v03` (ten documents), browser import review (`browser_test.py`). Missing: a guest test of semantic operations (`web_smoke.py` covers put/template/resolve/verify only) and an automated test that the agent token is denied writes (enforced in `src/web.rs`, untested; earlier listed as done by mistake). Live AI acceptance moved to v0.5 |
| v0.3.x | Security foundation and semantic hardening | Threat model, authenticated local principals, scoped read/write/proposal capabilities, protected storage and projections | Open | Done: [threat model](THREAT_MODEL.md) (required before v0.4), authenticated principals and journal actor (ADR-0013, ADR-0018), scoped grants, protected broker store and projections (`runtime_acceptance.py`). Missing: CI evidence at the commit that adds the threat model. (Isolated parsers moved to v0.4 criterion 2; live AI fixture and review metrics moved to v0.5.) |
| **v0.4** | Model-native runtime on Linux | See [v0.4 exit criteria](#v04-exit-criteria) | **Open** | 0 of 6 criteria done |
| v0.4.x | Secure collaboration and LAN | Authenticated TLS, sessions, per-object read permissions, multi-authority approvals, audit and abuse tests; no LAN before gate | Not started | |
| v0.5 | Governed agent execution | Capability-scoped execution, durable workflows, stale approval denial, idempotent external effects; live AI client acceptance (Codex, Claude, Ollama) with a live AI fixture, mixed-format import quality evaluation and review metrics | Not started | |
| v0.6 | Independent kernel research | Rust no_std x86-64, memory isolation, IPC, scheduling, device/storage/network mediation, secure boot/update; semantic and security parity | Not started | |
| v1.0 | Research OS release | All ten ASC oracles, security gates, fair comparator metrics, signed artifacts, documented trust model | Not started | |

## v0.4 exit criteria

| # | Criterion | Requirements | Status | Evidence | Missing |
|---|---|---|---|---|---|
| 1 | Privileged resource broker | R-020, R-021 | Open | UID-authenticated broker, protected store, per-request checks (`runtime_acceptance.py`) | Mediates only model objects (no files, network, devices). Single-threaded with a world-writable socket: any local user can stall it. Hand-written FFI instead of `libc` |
| 2 | Isolated workloads, including document parsers and importers | R-021, R-023 | Open | Fixed seccomp worker (checksum only), memory/CPU limits | No real program runs sandboxed. Document extractors run unsandboxed on the host ([T-12](THREAT_MODEL.md)). One sandbox for both: the document parser is the first real program |
| 3 | Policy enforcement and revocation | R-020, R-022 | Open | Revocation on next request; grants re-checked on replay (ADR-0018); app without grants observed as `denied` | Crash during a policy update (R-022) |
| 4 | Desired/observed service reconciliation | R-025 | Open | Dependency DAG, real start/stop, state after broker restart | Full [ASC-08](ASOT_CHALLENGE_SUITE.md#asc-08--self-modelling-os) fixture: configuration C with impact preview, injected restart failure recorded in the journal, safe retry, D unaffected. "Observed" today means process alive, not healthy |
| 5 | Hostile-process ASC-08 gate | R-021 | Open | Another UID cannot read the database file | Hostile workload attempting bypass via filesystem, IPC, network and devices, denied: the [hostile-process plan](THREAT_MODEL.md#hostile-process-acceptance-plan-v04-criterion-5) lists the attempts |
| 6 | Minimal OS differentiation check | R-025, [ADR-0012 gate](adr/0012-secure-model-native-os.md#os-differentiation-gate) | Not started | — | The ASC-08 scenario implemented twice: MBOS, and systemd units + Linux permissions + scripts configured with equal care (not a weak baseline). Measure: how many places define the same policy, which bypass attempts are denied, steps to recover after the injected failure. The result is accepted either way; if MBOS is not measurably better, revisit the differentiator before v0.6. The full comparison (realistic stack, overhead, all ten scenarios) stays in v1.0 |

Prerequisite: the [threat model](THREAT_MODEL.md) defines the adversaries every criterion is tested against; criterion 5 follows its hostile-process plan. Proposed order: (a) ASC-08 fixture → criterion 4; (b) crash during policy update → criterion 3;
(c) concurrent broker with per-connection limits and `libc` → criterion 1; (d) real sandbox, first
used by the document parser, talking only to the broker → criterion 2 and R-023; (e) hostile-process
bypass suite → criterion 5; (f) systemd comparison on the ASC-08 fixture → criterion 6. Critical path: (d) → (e).

## Decisions

Agreed with the owner on 2026-12-04. They replace the two open questions previously listed here.

1. **v0.3 work is not all closed before v0.4; each missing item goes where it depends.** The
   threat model was a prerequisite of v0.4 criterion 5 (you cannot test against an undefined
   adversary), so it was done first. Isolated parsers (R-023) are the same mechanism as v0.4
   criterion 2, so they are built together, with the parser as the first sandboxed program. Live
   AI acceptance, the live AI fixture, mixed-format quality evaluation and review metrics do not
   depend on the runtime, cost money and are not deterministic, so they move to v0.5, where agents
   are the subject. Keeping milestones open in parallel without a rule would make status unclear
   again.
2. **The OS differentiation gate is split.** A minimal comparison with systemd on ASC-08 is v0.4
   criterion 6: it tests the research hypothesis before investing in v0.4.x–v0.6, especially the
   kernel. systemd already offers service dependencies, observed state, cgroups and seccomp; MBOS
   must show a measurable benefit from one model and one policy governing data, documents and
   services together. The full measured comparison stays in v1.0.

## Definition of Done

Download → Build → Run → Test → Verify. A milestone is Done only when every exit criterion has:
supported environments, exact commands, expected outputs and failure cases (in README usage
sections), requirement IDs, known limitations and CI evidence for the exact commit (in this file).
Bootable milestones also need image checksums, emulator commands, expected console output and
shutdown instructions. No status without evidence.

## Principles

Prioritize the secure local runtime over UI expansion or LAN exposure. No production security
or independent kernel claim. The dedicated kernel remains a parallel research track after
portable resource/capability contracts exist; Linux support continues until runtime and security
parity is proven. Compare against plain files plus Git and an equivalently configured Linux stack
before claiming benefits.

# MBOS roadmap — single source of plan and status

**This file is the only authoritative source for milestones, exit criteria and status.**
Other documents link here and never restate milestone definitions or status (CI enforces this
for headings in README, CONTRIBUTING and docs). History belongs in [CHANGELOG](../CHANGELOG.md), decisions in ADRs,
requirement definitions in [REQUIREMENTS](REQUIREMENTS.md), scenarios in the
[ASOT Challenge Suite](ASOT_CHALLENGE_SUITE.md).

Architecture mandate: [ADR-0012](adr/0012-secure-model-native-os.md). Security and OS
differentiation are cross-cutting release gates, not late features. No schedule or performance
guarantees. A status changes only with linked evidence for an exact commit.

Status values: **Done** (all exit criteria have evidence) · **Open** (work started, criteria
missing) · **Not started**.

Last updated at commit `cd28fa3` on `master`.
Latest evidence: [verification run 47449219961](https://github.com/timetravel0/MBOS/actions/runs/47449219961)
and [boot run 47449220054](https://github.com/timetravel0/MBOS/actions/runs/47449220054), all steps green.

## Milestones

| Milestone | Scope | Exit criteria | Status | Evidence / missing |
|---|---|---|---|---|
| v0.0.1 | Architecture baseline | Docs, requirement IDs, ADRs | Done | `docs/`, ADR-0001…0002 |
| v0.1–0.2 | Truth Engine, boot appliance, ModelFS, local Workspace | Preserve verified regressions | Done | Latest evidence above: cargo tests, CLI workflow, browser acceptance, boot + persistence, guest API |
| v0.3 RC | Semantic operating environment, provider-neutral AI, import and analysis | Host/guest/browser, deterministic ten-document scenario, agent denial | Done | Latest evidence above. Host: `acceptance_v03` (ten documents), `agent_token_is_read_and_preview_only`. Guest: `web_smoke.py` marker `MBOS WEB GUEST SEMANTIC PASS` (semantic context, reviewed import, live render, impact, trace, agent denial). Browser: `browser_test.py` import review. Live AI acceptance moved to v0.5 |
| v0.3.x | Security foundation and semantic hardening | Threat model, authenticated local principals, scoped read/write/proposal capabilities, protected storage and projections | Done | [Threat model](THREAT_MODEL.md) (required before v0.4), authenticated principals and journal actor (ADR-0013, ADR-0018), scoped grants, protected broker store and projections (`runtime_acceptance.py`). Latest evidence above. (Isolated parsers moved to v0.4 criterion 2; live AI fixture and review metrics moved to v0.5.) |
| **v0.4** | Model-native runtime on Linux | See [v0.4 exit criteria](#v04-exit-criteria) | **Done** | All 7 exit criteria done |
| v0.4.x | Secure collaboration and LAN | Authenticated TLS, sessions, per-object read permissions, multi-authority approvals, audit and abuse tests; no LAN before gate | Done | All five [v0.4.x exit criteria](#v04x-exit-criteria) with evidence; design [ADR-0019](adr/0019-web-users-and-sessions.md) |
| v0.5 | Governed agent execution | Capability-scoped execution, durable workflows, stale approval denial, idempotent external effects; live AI client acceptance (Codex, Claude, Ollama) with a live AI fixture, mixed-format import quality evaluation and review metrics | Not started | |
| v0.6 | Independent kernel research | Rust no_std x86-64, memory isolation, IPC, scheduling, device/storage/network mediation, secure boot/update; semantic and security parity | Not started | |
| v1.0 | Research OS release | All ten ASC oracles, security gates, fair comparator metrics, signed artifacts, documented trust model | Not started | |

## v0.4 exit criteria

| # | Criterion | Requirements | Status | Evidence | Missing |
|---|---|---|---|---|---|
| 1 | Privileged resource broker | R-020, R-021 | Done | UID-authenticated broker, protected store, per-request checks (`runtime_acceptance.py`). Concurrent connections with per-UID limits, commit `f16b758`: [verification run 47312162444](https://github.com/timetravel0/MBOS/actions/runs/47312162444) (`MBOS BROKER CONCURRENCY PASS`: 20 stalled connections from one UID, excess closed, other UID and root served within 1.5 s) Host resources and `libc`, commit `faa5c5c`: [verification run 47336482091](https://github.com/timetravel0/MBOS/actions/runs/47336482091) (`MBOS RESOURCE HANDLES PASS`: `resource-open` passes descriptors for granted `file:`/`device:`/`tcp:` resources, journaled in `runtime-resource-access`; beyond-grant opens denied in `MBOS HOSTILE PROCESS PASS (124 attempts denied)`); runtime FFI through the `libc` crate. Denial-of-service bounds, commit `28d0ff2`: [verification run 47346405837](https://github.com/timetravel0/MBOS/actions/runs/47346405837) (`MBOS BROKER CONCURRENCY PASS`: 9 UIDs × 8 stalled connections, another UID served within 1.5 s; `MBOS BROKER LOAD PASS`, debug build, 10,000 objects and grants: slowest non-root request `list` 0.62 s, another UID 0.59 s and root 0.04 s while one UID loops `list` on 8 connections) | — (network namespace for broker-started processes deferred until services run arbitrary programs; they cannot create sockets today) |
| 2 | Isolated workloads, including document parsers and importers | R-021, R-023 | Done | Commit `c3b7993`: [verification run 47319328480](https://github.com/timetravel0/MBOS/actions/runs/47319328480) (`MBOS PARSER SANDBOX PASS`: DOCX parsed in a process under UID 61950; lying zip size, entity declaration, garbage and PDF refused; broker keeps serving; `open`, executable memory and `socket` die with SIGSYS) and [boot run 47319328433](https://github.com/timetravel0/MBOS/actions/runs/47319328433) (`MBOS SECURE PARSER SANDBOX PASS` in the musl guest). Rust/Python extractors give identical text (`test_document_extract.py`). Known limits, agreed with the owner: PDF not in the sandbox yet; the host tool `document_extract.py` still parses locally; no mount/network namespaces; general applications still not enabled (ADR-0016) | — |
| 3 | Policy enforcement and revocation | R-020, R-022 | Done | Revocation on next request; grants re-checked on replay (ADR-0018); app without grants observed as `denied`. Commit `96d62d9`: [verification run 47316223010](https://github.com/timetravel0/MBOS/actions/runs/47316223010), `MBOS POLICY CRASH PASS (18/20 updates committed before the kill)`: 20 SIGKILLs during policy updates; after each restart the journal verifies, generation is old or new, acknowledged updates are durable, effective access matches the stored policy; a proposal bound to an older generation is stale and cannot be approved | — |
| 4 | Desired/observed service reconciliation | R-025 | Done | Commit `c76f8f3`: [verification run 47304428745](https://github.com/timetravel0/MBOS/actions/runs/47304428745), marker `MBOS ASC-08 PASS` in `runtime_acceptance.py`. Configuration C changed only through a reviewed preview listing services and documents; unreviewed change refused; injected real restart failure recorded in the journal (`runtime-observed-A`); no restart loop; explicit retry; fixed C restores A; no change recorded for D. Observed state requires a health probe | — |
| 5 | Hostile-process ASC-08 gate | R-021 | Done | Commit `5725e98`: [verification run 47324380698](https://github.com/timetravel0/MBOS/actions/runs/47324380698), `MBOS HOSTILE PROCESS PASS (101 attempts denied)`: `tools/hostile_process.py` as UID 61666, without grants and with one read grant, with ASC-08 services running. Journal file, broker `/proc`/`ptrace`/signals, another UID's worker, broker socket path, devices, 2 MiB request, development tools on the secure database, and 15 broker operations beyond its grants: all denied; journal head unchanged; broker serving; worker alive. Limits: runs on the CI Linux host, not in the guest; network is not mediated by the broker (criterion 1); most file/process denials are Linux DAC, which MBOS relies on | — |
| 6 | Minimal OS differentiation check | R-025, [ADR-0012 gate](adr/0012-secure-model-native-os.md#os-differentiation-gate) | Done | Commit `76fffc7`: [verification run 47328732569](https://github.com/timetravel0/MBOS/actions/runs/47328732569), `ASC08_METRICS` from `runtime_acceptance.py` (MBOS) and `compare_systemd.py` (systemd), method in [COMPARISON](COMPARISON.md). **MBOS better:** removing B while A should run is refused before any effect (systemd: accepted, A stopped); the preview of a change to C lists services and the runbook (systemd: dependent units only, no documents); C's value is stored in 1 artefact (systemd: 2, drop-in and runbook); the runbook shows the configured value (systemd: stale until edited); recovery takes 2 actions (systemd: 5). **Equal:** failure recorded (hash-chained journal vs unit state and journald), desired vs observed distinguished, D unaffected, all unprivileged bypass attempts denied. **Configuration-dependent:** automatic restarts after the failure 0 vs 2 (with `Restart=on-failure`; 0 without it). Limits: one scenario chosen by the project, no overhead measured; the full comparison stays in v1.0 | — |
| 7 | Web interface to the runtime through a non-root gateway principal | R-020, R-026 | Done | Commit `0316e65`: [verification run 47311409767](https://github.com/timetravel0/MBOS/actions/runs/47311409767) (`MBOS RUNTIME WEB GATEWAY PASS`: gateway process is UID 61900; denied before grant; after grant services, object history and own proposals visible, proposal pending → committed after console approval; writes, reconcile, config, policy, approval and model-admin denied; other UIDs' proposals and ungranted history denied) and [boot run 47311409587](https://github.com/timetravel0/MBOS/actions/runs/47311409587) (`MBOS SECURE WEB GATEWAY PASS`: browser → guest gateway → broker, grant on the console, read and history). Page: services desired/observed live, capabilities, objects and documents with history, proposal submission and status. Threat model TB-8, T-23…T-26. Out of scope by design: LAN, TLS, multi-user sessions (v0.4.x) | — |

Prerequisite: the [threat model](THREAT_MODEL.md) defines the adversaries every criterion is tested against; criterion 5 follows its hostile-process plan.

Proposed order: (a) ~~ASC-08 fixture → criterion 4~~ done; (b) ~~web gateway → criterion 7~~ done; (c) ~~crash during policy update → criterion 3~~ done; (d) ~~concurrent broker
with per-connection limits, `libc`, host resources and load bounds → criterion 1~~ done;
(e) ~~real sandbox, first used by the document parser → criterion 2 and R-023~~ done; (f) ~~hostile-process bypass suite → criterion 5~~ done; (g) ~~systemd comparison on
the ASC-08 fixture → criterion 6~~ done. v0.4 complete.

## v0.4.x exit criteria

Design: [ADR-0019](adr/0019-web-users-and-sessions.md). Order agreed with the owner: 1 → 2 → 3 → 4 → 5. v0.4.x complete.

| # | Criterion | Requirements | Status | Evidence | Missing |
|---|---|---|---|---|---|
| 1 | Web users and broker-verified sessions (invite, argon2id password, expiry, logout, revocation, audit) | R-020 | Done | Commit `d7359a5`: [verification run 47442137833](https://github.com/timetravel0/MBOS/actions/runs/47442137833) (`MBOS WEB SESSIONS PASS`: user creation root-only and in UIDs 62000–62999; wrong or reused invite and short password refused; session runs as `uid:62001` with only its grants (secret, user record, write, policy, user-list, resource-open denied); wrong password and unknown user denied; login and sessions refused from a non-gateway UID; forged internal step closes the connection; logout, idle expiry, disable and reset end sessions; `runtime-session-log` = enrolled, login, logout, expired, login, revoked, enrolled, with no token or password in the journal) and [boot run 47442137708](https://github.com/timetravel0/MBOS/actions/runs/47442137708) | — (TLS, login rate limits and failed-login audit are criteria 2 and 4) |
| 2 | TLS for the gateway (generated certificate, fingerprint on the console, replaceable) | R-020, R-027 | Done | Commit `9196043`: [verification run 47443564407](https://github.com/timetravel0/MBOS/actions/runs/47443564407) (`gateway_serves_tls_with_a_generated_pinned_certificate`: certificate verified for 127.0.0.1 by a client trusting only it, fingerprint printed = served, kept across restarts, key 0600, `http` origin refused, plain HTTP gets no page; `MBOS WEB TLS PASS`: key root-owned 0600 in a 0700 directory, gateway UID 61900, all gateway and session traffic over verified HTTPS) and [boot run 47443564464](https://github.com/timetravel0/MBOS/actions/runs/47443564464) (`MBOS SECURE WEB GATEWAY PASS`: host pins the console fingerprint, HTTPS to the guest, plain HTTP not served) | — (no post-quantum key exchange with the ring provider; no certificate rotation; the user must compare the fingerprint once) |
| 3 | Multi-authority approvals declared in the policy | R-020, R-022 | Done | Commit `b09bdb1`: [verification run 47444597228](https://github.com/timetravel0/MBOS/actions/runs/47444597228) (`MBOS MULTI-AUTHORITY APPROVAL PASS`: invalid rules refused (duplicates, zero, more required than approvers, reserved object); rule "2 of alice, bob, uid 61001" on `contract`; root (not listed), the proposer and a reader not listed cannot approve; alice sees the proposal in `proposal-pending`, her approval counts once and commits nothing; bob's approval commits as `runtime-admin` with `runtime-approval-HASH` = [62001, 62002]; a direct change to the object or a policy change makes a half-approved proposal stale) and [boot run 47444597215](https://github.com/timetravel0/MBOS/actions/runs/47444597215) | — (root can still write objects and rewrite the policy, journaled; T-28) |
| 4 | Web abuse suite (brute force and rate limits, token reuse, CSRF, fixation, cross-user reads, slow or huge requests) | R-020, R-021 | Done | Code `651dbb5`, test fixes up to commit `b1a6f6b`: [verification run 47447583327](https://github.com/timetravel0/MBOS/actions/runs/47447583327) (`MBOS WEB ABUSE PASS` over HTTPS: forged `Origin`, `http` origin, `Sec-Fetch-Site: cross-site`, foreign `Host` and `text/plain` refused with a valid session, no cookie set; invented token refused, new token per login, no reuse after logout; bob cannot read alice's object, see others' proposals, list users or unblock; 70 KB body and 20 KB header refused; 8 connections dripping a real ClientHello all cut within 10 s, a 9th closed at once, normal service afterwards; 10 wrong passwords lock alice even for the right one, the address locks within 20 failures and blocks other accounts while existing sessions keep working; `failed`/`locked` journaled, unknown names not; `login-unblock` restores) and [boot run 47447583265](https://github.com/timetravel0/MBOS/actions/runs/47447583265) | — (not driven from a real browser; lockout can be used to deny logins for 15 minutes, T-26; in the VM all host clients share one address, T-29) |
| 5 | LAN gate: beyond host loopback only with TLS and sessions | R-020, R-021 | Done | Code `c95e487`, guest route fix `cd28fa3`: [verification run 47449219961](https://github.com/timetravel0/MBOS/actions/runs/47449219961) (`lan_gateway_requires_tls_and_accepts_only_sessions`: public host without TLS refused; certificate names the host; no console token; only that `Host`; nothing reaches the broker without a session) and [boot run 47449220054](https://github.com/timetravel0/MBOS/actions/runs/47449220054) (`MBOS SECURE LAN GATE PASS`: `MBOS_LAN=1` guest reached through the runner's non-loopback address, certificate verified for it against the console fingerprint, no token printed or accepted, user created on the console, enroll/identity/logout over the network). `run.sh` refuses `MBOS_LAN` without the secure profile, its gateway or a valid host name | — (passwords and limits only, no MFA or client certificates; exposure depends on the host firewall; T-30) |

Per-object read permissions already exist (per-UID grants, v0.3.x) and apply unchanged to web users.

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

3. **The runtime gets a web interface in v0.4, through a non-root gateway principal** (owner
   choice on 2026-12-04, criterion 7). The owner wants to try the system from a browser; the
   development Workspace does not show the runtime. A gateway that is just another broker client
   reuses the unified identity and grant model (ADR-0018) instead of opening a new privileged
   surface. Authenticated multi-user web sessions, TLS and LAN remain in v0.4.x.
4. **The first sandboxed program is a Rust DOCX/XLSX/text parser, without PDF** (owner choice
   on 2026-12-04, criterion 2). It runs under the strictest filter already proven by tests, inside
   the guest, with one small dependency. A general sandbox for arbitrary programs (namespaces,
   Python, `pdftotext`) would add more code and risk; PDF waits for a real need.

## Definition of Done

Download → Build → Run → Test → Verify. A milestone is Done only when every exit criterion has:
supported environments, exact commands, expected outputs and failure cases (in [USAGE](USAGE.md)), requirement IDs, known limitations and CI evidence for the exact commit (in this file).
Bootable milestones also need image checksums, emulator commands, expected console output and
shutdown instructions. No status without evidence.

## Principles

Prioritize the secure local runtime over UI expansion or LAN exposure. No production security
or independent kernel claim. The dedicated kernel remains a parallel research track after
portable resource/capability contracts exist; Linux support continues until runtime and security
parity is proven. Compare against plain files plus Git and an equivalently configured Linux stack
before claiming benefits.

## Simplification direction

See [upstream study](adr/0020-simplicity-and-upstream-study.md). Preserve current milestone evidence. Evaluate a narrow independent-kernel experiment in parallel with v0.5 rather than adding further Linux UI layers; architecture choice and code reuse require explicit evidence before changing the v0.6 target. No milestone status change.

## Native kernel experiment (separate branch)

Open: `native-kernel` carries a minimal x86-64 GRUB/Rust no_std boot and RAM-only budget demonstration using the existing capability predicate. Exit criteria for this first increment: independent QEMU boot, expected live/pinned values, denied simulated wrong principal/stale revision/generation and deterministic exit. CI evidence pending. This is not ring-3 isolation or durable ASOT. Subsequent gates: page protection and user mode, kernel-owned handle table and IPC, crash-consistent persistent model service, native UI. Existing v0.4.x evidence preserved; v0.6 remains gated by actual parity.

Native increment N02: first CI compiled the independent ELF but ISO packaging failed at `mformat` ([run 47487697528](https://github.com/timetravel0/MBOS/actions/runs/47487697528)); Linux regression workflows passed. Added mtools dependency, fixed ring-3 probe, user RX code/RW NX stack, TSS and interrupt gates, exact supervisor-read fault check. New acceptance not yet evidenced. Still no general process isolation, real handles/IPC or durable model. No release status promotion.

Native increment: prior run 47488941043 built ISO but QEMU timed out; both Linux pipelines passed. Corrected PDPT U/S flag and added serial GRUB/timeout diagnostics, fixed sequential user contexts, stack remapping, kernel-owned static handle rights/generation and mailbox. New evidence pending. Persistence and full isolation remain open.

Native evidence: [run 47491317510](https://github.com/timetravel0/MBOS/actions/runs/47491317510) passed independent boot, two fixed Ring-3 contexts, static handle denial, mailbox and stack probe; [run 47491317514](https://github.com/timetravel0/MBOS/actions/runs/47491317514) passed Linux verification. Next integrated increment replaces separate RAM demo with one fixed persistent budget journal, bounded ATA PIO, flush/readback, two-boot and corruption fixture. New CI evidence pending; no general crash atomicity, authentication, scheduler, desktop or semantic parity claim.

Native journal evidence: [run 47491628501](https://github.com/timetravel0/MBOS/actions/runs/47491628501) passed two-boot persistence and corruption denial; both Linux workflows green. Native Workspace increment: separate interactive VGA text-mode profile, fixed Ring-3 keyboard command client, kernel-rendered live/pinned projections, exact revision/value impact review, cancellation and durable commit; QMP keyboard and screen acceptance added. No status promotion before new CI evidence. General desktop, arbitrary models, process isolation, cryptographic journal and parity remain open.

Workspace evidence: [run 47492517191](https://github.com/timetravel0/MBOS/actions/runs/47492517191) passed keyboard review, screen and persistence; both Linux workflows passed. Pixel increment: banked VBE 640x480, layout in fixed Ring-3 client, bounded graphics syscalls, budget/report/contract/history navigation, real journal revision query, one-use matching input event. CI pending; generalized model engine, trusted UI for arbitrary apps, separate compositor and full security/semantic parity remain open.

Pixel workspace evidence: [run 47493137769](https://github.com/timetravel0/MBOS/actions/runs/47493137769) and both Linux regression runs passed. Windowed increment adds PS/2 mouse, software cursor, two movable overlapping windows, focus, close/restore taskbar, click selection and review/commit buttons; real QMP mouse acceptance added. New CI evidence pending. Resize/maximize, independent app windows, general compositor and generalized model engine remain open.

Windowed refinement: shared dynamic chrome, maximize/restore, constrained resize, mouse history buttons and corrected text-pointer bound across both RX pages. Mouse initialization explicitly drains pending bytes. Extended QMP acceptance. Previous windowed run 47493776531 was still in progress at inspection; no verified status change. Independent app windows, full compositor, responsive layout and metamodel remain open.

Desktop evidence: [run 47493776531](https://github.com/timetravel0/MBOS/actions/runs/47493776531) and [run 47493991810](https://github.com/timetravel0/MBOS/actions/runs/47493991810) passed window interaction and resize/maximize acceptance. Added shared Button/NumberField primitives and direct numeric input with bounded digits, Backspace, explicit review and persisted recovery fixture. New evidence pending. No general toolkit, independent compositor, Unicode editor or metamodel parity claim.

Numeric editing evidence: [run 47494175501](https://github.com/timetravel0/MBOS/actions/runs/47494175501) and both Linux workflows passed. Runtime increment separates assembly toolkit/desktop source and adds a built-in report worker with distinct RX mapping, private stack, kernel-selected read-only principal, launch/return and denied writes. CI pending. No scheduler, dynamic loading, arbitrary application sandbox or independent app window claim; generalized metamodel remains open.

Runtime evidence: [run 47494691080](https://github.com/timetravel0/MBOS/actions/runs/47494691080) passed report-worker launch/return and existing desktop/boot acceptance; Linux verification passed, boot image run still in progress at inspection. Added native footprint CI guard comparing source, external packages, ELF, PT_LOAD and ISO against same-runner parent build; timing JSON from existing acceptance fixtures. Consolidated contradictory historical native README descriptions. No measured new baseline until CI completes; PT_LOAD is not resident RAM, host wall clock is not isolated kernel latency. Scheduler and metamodel remain open.

Footprint evidence: [run 47495151719](https://github.com/timetravel0/MBOS/actions/runs/47495151719) passed; 1435 nonblank source lines, probe ELF 44584 B, workspace ELF 55208 B, workspace PT_LOAD 143036 B, workspace ISO 11929600 B, zero external packages, no budget violations. Next increment replaces one-shot app return with two fixed cooperative contexts, saved integer registers and IRET frame, yield/desktop render/resume/exit, isolated stack verification and ordered serial acceptance. New CI pending. No preemption, general scheduler, arbitrary apps, FPU context or semantic parity claim.

Cooperative runtime evidence: [run 47495395548](https://github.com/timetravel0/MBOS/actions/runs/47495395548) passed, Linux verification passed. Next increment uses full integer trap frames and legacy PIT IRQ0 one-shot report preemption, shared context switch, 16-slice execution budget and ordered preemption/yield/resume acceptance. Desktop explicitly resumes worker; desktop and kernel are not preemptible. No FPU context, general scheduler, asynchronous input or arbitrary-code safety claim. New evidence pending; exhaustion path not independently tested.

Metamodel increment: extracted a small typed three-object registry with stable IDs, authority, live/pinned edges, common resolver using exact journal history, write/replay value constraints and derived direct impact. Boot acceptance checks unknown objects and denied writes. Existing on-disk format unchanged, no duplicate state or external packages. Prior preemption run 47495759759 was in progress at inspection; new CI evidence pending. Dynamic object creation, persisted ontology and generalized graph/host parity remain open.

Metamodel [run 47495904341](https://github.com/timetravel0/MBOS/actions/runs/47495904341): all functional boot/workspace tests passed, including timer preemption; footprint failed because probe ELF grew 4544 B against 4475 B allowance (69 B excess). Linux verification passed. Correction shares journal decode validation, removes redundant formatted object diagnostics, binds resource names to catalog, adds independent raw-sector assertions and eight malformed-image cases plus abandoned draft/read-only reboot tests. Parent comparison retained and pre-regression c054d3a anchor added; thresholds unchanged. New CI pending; no claim of repaired footprint until measured.

Behavioral increment: eight independently runnable Rust host tests import actual native journal/metamodel modules with a faultable in-memory sector adapter. Covers financial value boundaries and baseline, stale/competing writes, journal capacity, pre-write errors, ambiguous durable commit/readback failure, torn record and recovery I/O errors. Mandatory CI step, no production binary changes. Previous correction run 47496195083 still in progress at inspection; no release status change. Generalized persistent object identities remain pending until regression gate passes.

Correction and host behavioral evidence: [run 47496195083](https://github.com/timetravel0/MBOS/actions/runs/47496195083), [run 47496352445](https://github.com/timetravel0/MBOS/actions/runs/47496352445) passed; probe ELF 45088 B, workspace 56000 B, 1610 nonblank source lines, zero dependencies, no footprint violations. Added bounded typed scalar object records to same journal and probe-only mediated create/update/read operations, project progress and engineering test-result cases, raw-byte and valid-CRC malformed extra records, host independent mutation/recovery test. New CI pending; no desktop creation, dynamic schema or host parity claim.

Multi-object [run 47496785151](https://github.com/timetravel0/MBOS/actions/runs/47496785151): all functional and host tests passed; historical footprint anchor rejected probe ELF growth 4768 B versus 4475 B allowance and source growth 163 versus 156 lines. Consolidated common record validation and repetitive assembly fixture calls; no threshold changes. New CI pending. OS-first direction approved: docs/OS_SCENARIOS.md defines actual OS behaviors, AGENTS.md prohibits business applications as kernel objectives. Next vertical slice is durable named notes and shared authorized access via a mouse-first explorer/editor; existing domain fixtures remain tests only.

UI evidence increment: preserve actual QMP framebuffer PNGs at named desktop checkpoints and reboot, serial logs, best-effort failure capture; upload always in native CI. No guest code changes. Previous correction run 47497078351 in progress at inspection; no verified new screenshot yet. Notes/editor work remains gated on footprint recovery.

[Run 47497078351](https://github.com/timetravel0/MBOS/actions/runs/47497078351) passed host/boot/workspace tests and source growth guard, but probe ELF 49600 B exceeds anchor ceiling 49227 B by 373 B. Follow-up prevents LTO duplication of shared CRC, record encoding, persistence and object lookup/validation paths. No budget or test changes. Actual size improvement and UI artifact generation remain to be verified in CI.

Quality policy revised by owner: [run 47497374276](https://github.com/timetravel0/MBOS/actions/runs/47497374276) passed all nine host behavior tests, native boot and desktop acceptance and uploaded real [UI evidence](https://github.com/timetravel0/MBOS/actions/runs/47497374276/artifacts/15923375837); failed only historical footprint anchor (probe 49664 B, limit 49227 B). Speculative last-commit no-inline attributes reverted because measured size worsened. Footprint remains reported against parent with warnings, historical anchor removed; linker constraints unchanged. Mandatory Clippy correctness on both profiles, advisory cognitive complexity and existing behavior/security/recovery/UI checks retained. No claim of passing new CI until verified. Next priority OS02 persistent note/editor, not binary-size optimization.

Owner-approved ARM64 experiment: arm64-native branches from 6a372d7; pinned vibeOS revision 95012b38d239eb24bb902412b7308bf8873d0edc as source submodule with upstream MIT notice, immutable-source verification, original host/kernel/UI/filesystem test workflow and screenshot/log artifacts. Integration decision in docs/ARM64_INTEGRATION.md. No merge to master or native-kernel. The initial baseline is unmodified upstream; MBOS model service integration, protected storage and authenticated IPC remain open. New CI evidence pending.

ARM64 A1 initial increment: run 47498801616 confirmed pinned source checkout, license verification, and toolchain setup; combined host-test step failed, log unavailable during running job. Split upstream host tests per package with retained logs and continue kernel tests independently after a failure (no continue-on-error or suppressed final status). Added portable no_std document edit contract importing existing capability predicate, exact object-scoped grants, bounded UTF-8 wire decode, revision conflict/overflow and revocation checks; host tests and ARM64 cross-compilation configured. Not yet linked into guest, no storage/transport or security parity claim. Baseline GUI evidence pending.

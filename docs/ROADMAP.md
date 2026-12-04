# MBOS roadmap — secure model-native operating system

Architecture mandate: [ADR-0012](adr/0012-secure-model-native-os.md). Security
and OS differentiation are cross-cutting release gates, not late features.
The ten ASC scenarios retain their IDs; R-020–027 extend their acceptance.
Release status follows exact evidence.

| Milestone | Scope | Exit criteria |
|---|---|---|
| v0.1–0.2 | Existing Truth Engine, boot, ModelFS, local Workspace | Preserve verified regressions |
| v0.3 RC | Semantic operating environment, provider-neutral AI, import and analysis | Host/guest/browser, deterministic ten-document scenario, agent denial |
| v0.3.x | Security foundation and semantic hardening | Threat model, authenticated local principals, scoped read/write/proposal capabilities, protected storage and projections, isolated parsers/agents, live AI fixture and review metrics |
| v0.4 | Model-native runtime on Linux | Privileged resource broker, isolated workloads, policy enforcement and revocation, desired/observed service reconciliation, hostile-process ASC-08 gate |
| v0.4.x | Secure collaboration and LAN | Authenticated TLS, sessions, per-object read permissions, multi-authority approvals, audit and abuse tests; no LAN before gate |
| v0.5 | Governed agent execution | Capability-scoped execution, durable workflows, stale approval denial and idempotent external effects |
| v0.6 | Independent kernel research | Rust no_std x86-64, memory isolation, IPC, scheduling, device/storage/network mediation and secure boot/update path; semantic and security parity |
| v1.0 | Research OS release | All ten ASC oracles, security gates, fair comparator metrics, signed artifacts and documented trust model |

Prioritize secure local runtime over UI expansion or LAN exposure. The existing
v0.3 candidate is experimental; no production security or independent kernel
claim. Dedicated kernel remains a parallel research track after defining portable
resource/capability contracts. Linux support continues until selected runtime
and security parity is proven. No schedule or performance guarantees.

First v0.3.x runtime increment: UID-authenticated local broker, protected dedicated store and policy-generation read/write checks. Next: isolated service account and workload runner, secure semantic projection, dependency-aware service lifecycle and observed-state reconciliation; ASC-08 remains open.

Next runtime candidate: protected current document projection, admin semantic provisioning, dependency DAG and model-driven actual worker lifecycle. Browser overflow fix. Remaining: scoped typed queries and import, general workload sandbox, resource/device broker, policy compilation/revocation beyond requests, observed health and failure evidence, secure MCP/UI integration, secure boot, dedicated kernel. No release promotion without evidence.

Integrated runtime candidate: scoped typed reads, persistent scalar agent proposals with separate root approval and stale-policy rejection, secure UID MCP adapter, fixed-worker seccomp readiness, portable capability predicate, offline signed-bundle verifier. Remaining work remains mandatory: general workload sandbox, authenticated multi-authority, secure Workspace/ModelFS, continuous reconciliation and real resources, trusted boot/checkpoints, dedicated kernel and comparative ASC acceptance. No manual tests executed before integration; push CI remains enabled.

Unified v0.4 candidate: opt-in secure guest profile with a single broker-owned journal, root semantic API, immutable application manifests, capability ceiling, worker memory/CPU limits, periodic reconciliation, five console client roles and integrated host/guest fixtures. These are not general sandboxed native applications or a secure graphical desktop. Remaining v0.4 gates: authenticated non-root graphical sessions, full mediated semantic access and multi-authority, general application sandbox, resource/IPC/network mediation and real application behavior, secure ModelFS, live AI and full ASC-08. No manual tests until the complete integration is available; automatic CI may run on push.

Latest v0.4 candidate adds actual bounded worker computation over authorized data, local UID-authenticated graphical panels, mediated file projection, document proposals and approval rechecking app ceilings. General native code sandbox, guest desktop/login, mounted secure ModelFS, network/device mediation and full acceptance remain open. No manual intermediate tests; release criteria unchanged.

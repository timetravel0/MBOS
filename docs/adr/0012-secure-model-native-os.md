# ADR-0012 — Secure by design, model-native operating system
Status: accepted architectural direction; controls require implementation and evidence.

MBOS must deliver OS-level value, not just a semantic application. Managed resources
include identities, processes, applications, files, IPC, services, network endpoints,
devices and capabilities. The model describes durable policy and desired state;
the kernel or trusted platform reference monitor enforces access. Observations
are evidence, not automatically authoritative desired state. Do not query a graph
database on every syscall: compile validated policy into bounded enforcement
structures, with atomic generation activation and fail-closed behavior.

## Non-negotiable invariants
- Deny by default, least privilege, complete mediation and unforgeable capability
  handles bound to authenticated subjects, object, operation and scope.
- Distinguish read, propose, approve, execute, delegate, revoke and administer.
  Authority over a model object is not automatically permission to read it,
  access its physical resource, execute code or grant capabilities.
- Separate privileged truth/policy services from untrusted apps, agents, import
  parsers, drivers where practical, and UI. No raw SQLite or unrestricted device
  access from ordinary workloads. Kernel/platform enforces the boundary.
- Policy evaluation includes graph traversal, historical reads, exports, search,
  ModelFS, backup, MCP and metadata; do not leak hidden nodes via counts or errors.
- Model writes and policy generation transitions have explicit ordering. Runtime
  revocation invalidates existing handles where feasible; define bounded
  revocation semantics for in-flight work and offline resources.
- Secure boot/update chain, signed manifests, trusted checkpoints, protected
  keys, recovery and anti-rollback policy; hashes alone do not authenticate.
- External documents and AI outputs are untrusted; parser isolation, resource
  quotas, explicit egress grants, no secrets in prompts or journal. Agents
  cannot approve their own privileged actions by default.
- Durable desired state is distinct from observed state; external effects are
  reconciled and recorded; fail closed on missing policy or unavailable monitor.
- Minimize trusted computing base. Use mature platform facilities on Linux
  before reimplementing them; portable semantic conformance is necessary but
  not sufficient for kernel replacement.

## Platform boundary
Linux appliance is a development substrate, not currently an isolated MBOS
multiuser OS. Root, host administrator, raw disk access and the current declared
actor mechanism can bypass existing logical controls. Do not claim resistance
to those actors. Prototype a reference monitor using OS identities, isolated
service accounts, Unix IPC peer credentials, restricted filesystem permissions,
namespaces/seccomp/LSM where appropriate, and brokered execution. No arbitrary
shell command from a model object. Prove bypass denial with a hostile workload.
Dedicated kernel track: Rust memory safety with audited unsafe boundaries,
user/kernel separation, page tables, capability IPC, interrupt/device mediation,
scheduler quotas, verified boot and recovery. Hardware/firmware and administrator
trust assumptions must be explicit. No claim of formal verification.

## OS differentiation gate
Demonstrate the same policy across independent applications and an untrusted
process: model-driven resource discovery, access authorization, revocation,
dependency-aware service lifecycle, preflight impact, observed-state feedback,
and restart recovery. Compare to Linux with a realistic application stack and
equivalent access controls, not a deliberately weak baseline. Measure manual
policy duplication, bypass attempts, enforcement overhead and recovery.
A web application sharing a database does not satisfy this gate.

# ADR-0015 — Governed proposals and fixed-worker isolation

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: implemented candidate; no manual intermediate tests.

The broker mediates current typed reads conservatively (schema and every
relation target authorized; pinned historical links denied), and a local
MCP bridge provides read/render/propose through kernel UID. Only explicit
sharing permits external AI use. Agent UID must not be root. Proposal records
are journaled, immutable through the public broker API, bound to expected target
revision and policy generation. Root review/approval binds current journal head;
a receipt in the target revision makes retries idempotent. Scope: flat scalar
changes only, no external execution, not authenticated multi-human approval.
No general-purpose agent sandbox; Codex/Claude retain their own OS permissions.

Fixed built-in workers on x86-64 Linux drop UID/GID, inherit no supplementary
groups, set no_new_privs and install a default-kill seccomp filter after exec.
Only stdin read, stdout write, exit and sigreturn are allowed. Broker waits
for readiness before reporting running. This does not sandbox arbitrary apps
or isolate the pre-filter dynamic loader. Parent death and pipe EOF terminate
worker. Service preview binds proposed payload, head and expected revision.

The allocation-free capability predicate is shared by Linux enforcement and
future kernel design. Trusted grant construction is required; it is not a
kernel handle table. Offline signed bundle verifier checks a separately trusted
public key and exact artifact list; no signing key generated, no secure boot,
anti-rollback or hardware attestation claim.

Remaining gates: continuous resource/health supervision, general workload
isolation, typed writes/import governance, secure graphical session, TLS/LAN,
hardware mediation, trusted checkpoints and boot, independent kernel and
all ten challenge oracles. No production release claim.

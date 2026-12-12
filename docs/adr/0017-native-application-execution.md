# ADR-0017 — Isolated native application computation and local graphical client

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: v0.4 integration candidate; no manual intermediate testing.

The fixed worker now processes a bounded binary frame (up to 32 KiB) after
seccomp activation and returns byte count, noncryptographic checksum and
newline count. It is an actual isolated computation on broker-authorized
model data, not a general application execution environment. app-call checks
caller UID, manifest entry, current grants, desired state and live child; even
root diagnostics evaluate model access under the application UID. No arbitrary
code, filesystem, network or device syscall is enabled. Worker failure stops
that worker and periodic reconciliation may restart it.

The local graphical client runs as a non-root UID in an already authenticated
Linux desktop session. It provides five panels, with model reading, template
proposals, isolated read computation, own capability inspection and scalar
proposals. No HTTP, no browser token, no direct DB. Administrative approval
remains on trusted console. This is not a guest graphical desktop or a new
authentication service. It does not sandbox the external GUI itself.
The file-read operation exposes mediated current JSON/Markdown projections,
not a mounted FUSE filesystem.

Document proposal supports current floating scalar references only, checks
old and new dependencies against proposer grants, preserves source metadata,
and records approval receipt in the new revision. Approval uses current app
ceiling and policy generation. Root review is required. No historical access
or typed writes for unprivileged actors, no multi-authority workflow.
External Codex/Claude clients remain independently permissioned.

Remaining v0.4 release gates are not waived: actual general application
sandbox and executable package lifecycle, isolated interactive guest sessions,
secure mounted ModelFS, complete resource/IPC/network mediation, full semantic
multiuser authority, live AI and comparative ASC-08. The network-off profile
is deliberately maintained. No production security claim.

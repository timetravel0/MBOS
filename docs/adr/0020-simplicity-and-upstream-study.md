# Simplicity and independent kernel study

Reference: https://github.com/DimitriFourny/vibeOS (MIT), README and CLAUDE.md,
reviewed 2026-12-05. Upstream claims are not independently validated.
No upstream source copied in this change.

Adopt a unified contributor contract and thin cargo xtask entry point, reusing
existing scripts. Preserve the authoritative roadmap and working Linux system.
Study handle rights, userspace compositor, bounded IPC, event-driven scheduling,
and crash-consistent storage. Evaluate only the smallest reusable modules with
a pinned upstream revision, license notices, dependency review and isolated
conformance tests. ARM64 upstream is not a drop-in replacement for MBOS x86-64.
Do not import unaudited cryptography or assume upstream's single-user filesystem
provides access control.

Recommended next decision: a narrow independent-kernel experiment in a separate
branch; evaluate ARM64 reuse versus existing x86-64 plan by boot, user isolation,
handle denial, IPC and one durable model transaction. No full desktop fork,
no second authoritative model and no kernel replacement until parity evidence.
Prefer a minimal kernel plus one model service and one native client.

# MBOS becomes ARM64 only: removal of the Linux profile and the native kernel

Status: approved by the owner, 2026-12-12. ROADMAP remains the only place for
verified status.

## Intent

The owner uses only the ARM64 desktop. The Linux profile (host core, boot
appliance, web gateway, CLI) and the paused x86-64 native kernel are not used,
yet every model rule exists twice, CI boots a whole Linux appliance, and the
documents describe two systems. MBOS becomes one system: ARM64 on pinned
vibeOS.

## Decisions (owner, 2026-12-12)

- Remove the Linux profile and `native/`.
- Port to ARM64 only what the desktop needs, each as its own later project,
  in this order: durable per-object ACL (P0), mandatory governance (P0),
  baselines / configuration management (with suspect links after).
- Not ported: web gateway (TLS, sessions, LAN), host CLI, semantic import
  with AI providers (to be redesigned for ARM64 with v0.5 agent governance).
- Order A: remove first, then port. The removed code stays retrievable at
  git tag `linux-final`.

## Approaches (order)

- **A. Remove first, then port (chosen).** ARM64 features are new `no_std`
  implementations, not code moves; the tag is enough as reference. One
  system from now on; CI shorter at once. Cost: ARM64 temporarily lacks
  per-object ACL and baselines that Linux had, which nobody used.
- B. Port first, then remove: the literal AGENTS.md rule, but two systems
  maintained for weeks. The rule protects users and data during a
  migration; there are none on the Linux profile.

## Goals

- Delete: `src/`, `tests/`, `boot/`, `native/`, `workspace/`, `tools/`,
  `examples/`, root `Cargo.toml`, `Cargo.lock`, `.github/workflows/boot.yml`,
  `.github/workflows/native.yml`, `tests/conformance.rs` (host side of the
  conformance suite).
- `ci.yml` keeps only checks that still apply: the single-source-of-status
  docs gate and the rustfmt check of `arm64/mbos`.
- New ADR-0026 records the decision; ADRs that assume the Linux or native
  profile (0001 host-first, 0002 boot-first, 0009 kernel independence,
  0016 unified runtime profile and any other found) are marked superseded by
  it, not deleted.
- AGENTS.md: replace "Keep the working Linux profile…" and the "both native
  profiles" Clippy line with the ARM64-only rule; `cargo xtask` refers to the
  staged ARM64 tree.
- README, CONTRIBUTING, USAGE, THREAT_MODEL, REQUIREMENTS, ARCHITECTURE,
  ASOT_CHALLENGE_SUITE, COMPARISON, AI_INTEGRATION, PROTOTYPE, SECURITY,
  LICENSING: remove or rewrite what describes removed code. A document that
  only describes removed code is deleted (builder's call per document,
  listed in the PR).
- ROADMAP: Linux milestones (v0.1–v0.4.x) and the native track marked
  "retired at `linux-final`", their evidence kept as history; v0.6 (x86-64
  kernel research) rewritten or retired; P0s restated as ARM64 work.
- Conformance suite: ARM64 side and `vectors.txt` stay; README drops the
  host per-side expectations.

## Non-goals

- No change to ARM64 code or behaviour.
- No porting in this PR.
- No rewrite of ADR history beyond the superseded marks.

## Anti-goals

- Anything under `arm64/` breaks or loses CI coverage.
- A residual risk disappears from ROADMAP because the code that carried its
  mitigation was deleted: P0 ACL and governance stay open, now for ARM64.

## Evidence

- ARM64 workflow green on the PR (unchanged jobs); `ci.yml` green.
- `grep` over remaining docs shows no reference to removed paths except in
  ROADMAP/CHANGELOG/ADR history.
- Tag `linux-final` pushed at the last commit before removal.

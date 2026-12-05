# MBOS engineering contract

Read docs/ROADMAP.md for the sole authoritative plan and evidence; read
docs/THREAT_MODEL.md and ADR-0012 before modifying a trust boundary.
The purpose of MBOS is governed, model-native execution, not a clone of
a general desktop OS.

- One authoritative journal; derived views are replaceable.
- One mediated resource interface; no alternate privileged write path.
- Prefer fewer components and small stable interfaces. Remove obsolete paths
  only after migration and regression evidence. Do not duplicate model logic.
- Use stable Rust; keep unsafe code narrow, justified and reviewed.
- Deny by default; no AI self-approval; never export secrets by default.
- Prefer existing maintained security libraries over homemade cryptography.
  Zero dependencies is not a security objective.
- Keep the working Linux profile while developing a minimal independent kernel.
  Do not implement unrelated desktop utilities merely for feature parity.
- Keep acceptance fixtures hermetic and independent of real provider credentials.
- Review security-sensitive diffs independently; distinguish implementation
  from verified behavior. Integrate coherent increments before final acceptance;
  do not suppress CI or conceal failures.
- Use cargo xtask for common host build/run/check commands.
- Update USAGE for behavioral changes. Status and CI links belong only in ROADMAP.

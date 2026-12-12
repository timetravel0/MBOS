# Licensing

MBOS is licensed under the [Apache License 2.0](../LICENSE), approved by the owner on 2026-12-04.

The ARM64 system is built on [vibeOS](../arm64/vibeos) (MIT License, pinned as a git submodule;
its license notice is kept intact in `arm64/vibeos/LICENSE`). MBOS's own code links only vibeOS
crates (for example `vibe-crypto`, `vibe-rt`); MIT is compatible with Apache-2.0.

Dependencies of the removed Linux profile (ADR-0026) are listed in this file at tag
`linux-final`.

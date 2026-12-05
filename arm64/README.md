# MBOS ARM64 foundation experiment

The original MBOS Linux and x86-64 native profiles remain intact. This directory
pins the complete upstream vibeOS source as a git submodule, not a fork of the
MBOS data model. See upstream LICENSE (MIT) and assets/fonts for OFL notices.
No upstream functionality is yet claimed as MBOS semantic or security parity.

```sh
git submodule update --init arm64/vibeos
bash arm64/verify-upstream.sh
cd arm64/vibeos
cargo xtask run --release --tcg --no-net --res 1280x800
cargo xtask test --release --tcg
cargo xtask e2e --release --tcg --no-net
cargo xtask fstest --release --tcg --no-net --iterations 3
```

Install QEMU aarch64 and Rust via rustup first; the upstream toolchain file
pins the version and targets. Use disposable VM disks only. Never supply
real API keys or SSH credentials. The baseline tests may use hermetic network
fixtures; no production networking or secret storage is approved.

Architecture: reuse the upstream kernel, scheduler, memory, drivers, COW
filesystem, compositor, widget toolkit, app framework, terminal, editor and
file manager where suitable. MBOS-specific code belongs outside the upstream
submodule. Changes to upstream are reviewed, maintained patches or a dedicated
fork, not ad hoc edits in a detached checkout. The first MBOS vertical slice
is an authorized model object edited and read through separate GUI processes,
with durable revisions and recovery. See docs/ARM64_INTEGRATION.md.

Portable MBOS contract: `model-core.rs` imports the original `src/capability.rs`
without duplicating policy logic. It checks a bounded UTF-8 document edit,
object-specific grant, principal, generation and revision precondition. Host
unit tests and ARM64 no_std compilation are in CI. It is not yet a guest
service, storage engine or authenticated transport. The trusted caller must
bind grants to handles and serialize validation with durable commit.

The guest IPC acceptance stages the pinned upstream in a disposable Git
worktree, adds only a local MBOS probe program and builds it using upstream
xtask. Two separate processes exchange bounded edit messages over inherited
channel handles. No named-service discovery, persistent model store or
production identity is implied. This is an ephemeral transition test, not
an authoritative editor. Run `bash arm64/guest-test.sh`. The upstream editor
and files pure tests run via `bash arm64/host-app-tests.sh`, avoiding ARM-only
syscalls on x86 Linux while retaining the actual library sources.

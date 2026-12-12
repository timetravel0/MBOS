# ADR-0002 — Prioritize a bootable appliance

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: implemented; smoke test passed on branch `asot-core` at ee5d118 ([run 47228613046](https://github.com/timetravel0/MBOS/actions/runs/47228613046)) after adding `-cpu max`.

Decision: ship a minimal Linux-based x86-64 guest with BusyBox, MBOS CLI and persistent virtio disk before expanding the host API. Use QEMU direct kernel boot (kernel + initramfs, not ISO or firmware boot). Keep the independent kernel goal; do not label the bootstrap as a custom kernel.

Acceptance: CI boots twice, writes an authoritative object, runs the document demo, shuts down, and reads the same object after reboot. Publish a checksum-bearing bundle only after the smoke test succeeds. Local shell is privileged and networking disabled; not a production security boundary. No hardware installation supported. Build requires Linux x86-64, dependency downloads and distribution kernel/modules.

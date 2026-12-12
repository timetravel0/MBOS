# ADR-0007 — Live read-only ModelFS

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: implemented candidate, CI pending.

Use Linux FUSE 3, not a second source of truth. The adapter exposes current data as JSON and documents as resolved Markdown. It invokes the existing engine directly with argv (no shell). Directory names derive from validated object IDs; each open captures bytes from a single database snapshot. Disable caching and use direct I/O so reopen observes commits. No write-back, no authentication guarantee, no cross-file snapshot; baseline render remains the frozen multi-file export mechanism. Guest build carries the exact libfuse/glibc runtime dependencies and fuse module closure. Tests cover mount, read, update, reopen, rejected write, unmount and reboot. Future transactional write-back requires conflict handling and explicit authority checks.

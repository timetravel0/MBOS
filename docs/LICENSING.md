# Licensing

MBOS is licensed under the [Apache License 2.0](../LICENSE), approved by the owner on 2026-12-04.

Direct dependencies and their licenses, all compatible with Apache-2.0: `rusqlite` (MIT), the
bundled SQLite (public domain), `serde_json` (MIT or Apache-2.0), `sha2` (MIT or Apache-2.0).
The boot image is built from the build host's Linux kernel (GPL-2.0) and BusyBox (GPL-2.0); they
are separate programs, not linked into MBOS, and are not distributed in this repository.

# Contributing

Use English for shared documentation and code. Link each change to requirement or ADR IDs; add tests and evidence for behavioral changes. Keep proposed, implemented and verified statuses distinct. Prefer small reviewable commits. Never commit credentials or private source data. Licensing remains pending owner approval.

## Mandatory milestone verification gate

Every feature PR must update README usage or verification instructions when behavior changes. A milestone is complete only when README provides prerequisites, exact download/build/run/test commands, expected outputs and failure cases, supported environments, requirement IDs, limitations and actual verification evidence tied to the tested commit. Future scenarios must be marked planned. No issue closure based only on code presence. Bootable milestones must include image checksums and reproducible emulator instructions. See [README](README.md#how-to-test-every-milestone).

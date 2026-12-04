# MBOS roadmap — semantic platform

Release status is based on exact commit evidence, not feature existence.
The last pre-completion candidate 733e22c passed the QEMU boot workflow but
failed the host what-if test (SQL parameter binding); correction is included
in the next candidate. No release promotion until the acceptance gates pass.

| Milestone | Scope | Exit criteria |
|---|---|---|
| v0.1 | Truth Engine, persistence, CLI, Linux boot, ModelFS | Existing verified core/boot regressions |
| v0.2 | Local graphical Workspace, Model API | Browser and guest API regression |
| v0.3 RC | Semantic operating environment: typed ontology, identities, graph, import, provider-neutral AI, analysis, review | Host/guest/browser CI, ten-document deterministic acceptance, no mutation on preview, agent token denial |
| v0.3 release | Real document and AI acceptance | Codex/Claude connection and live extraction quality, review effort metrics, mixed-format fixture, resolved defects |
| v0.3.x | Semantic hardening | Authenticated multi-authority approvals, protected provenance, richer ontology composition and reasoning, OCR/layout fidelity, policy-enforced revalidation |
| v0.4 | Self-modelling OS and secure LAN | Typed resources/services, desired vs observed, reconciliation, TLS and authenticated sessions; ASC-08 |
| v0.5 | Governed agent execution | Durable action policies, stale approvals rejected, idempotent multi-object execution; ASC-05/07 |
| v0.6 | Independent kernel research | Rust no_std x86-64 boot, memory, IPC, storage/network and conformance; ASC-09 |
| v1.0 | Research release | All ten ASC oracles and fair comparator measurements, reproducible release bundle |

Kernel development remains a parallel research track, not a dependency for
semantic usability. Linux remains supported until selected vertical-slice
parity is proven. No schedule or performance guarantees.
See [Challenge Suite v0.3](ASOT_CHALLENGE_SUITE.md) and [AI integration](AI_INTEGRATION.md).

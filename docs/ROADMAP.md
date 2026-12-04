# Roadmap

- v0.0.1: proposed architecture, requirements, ADR and examples.
- v0.1: host Rust CLI and persistent object graph; UC-01 end-to-end tests, including crash recovery.
- v0.1.1: bootable Linux-based appliance in QEMU with persistent disk, serial shell and Truth Engine. Prioritized before API expansion; independent kernel remains a separate milestone.
- v0.1.2: friendly model commands, standalone launch bundle, safe disk initialization, user-oriented acceptance suite.
- v0.1.3: consistent file projections, guided workspace and verified backups; evaluate live model filesystem.
- v0.1.4: model-native documents with inline live/pinned references and plain-text/file rendering; live filesystem remains separate.
- v0.1.5: read-only live Linux FUSE ModelFS; write-back remains gated on transaction semantics.
- v0.2.0: local graphical Workspace and allowlisted model API (host and QEMU CI verified at e464f40).
- v0.2.1: browser end-to-end verification, transport-independent Model API and UX polish (candidate).
- v0.2.2: ontology registry and typed instance validation (candidate).
- Secure workspace: authenticated LAN mode with TLS, sessions, actor mapping and policy checks; no LAN exposure before these gates.
- v0.2.3+: typed relationship graph, traceability, predictive impact, coverage and ontology registry.
- Semantic import track: artifact ingestion, versioned ontology proposals, evidence-linked AI extraction, identity reconciliation, staged approval and atomic import; ASC-10 (Challenge Suite v0.3). Start deterministic fixtures before live AI and DOCX/PDF adapters.
- v0.3: Semantic Operating Environment (integrated candidate): native ontology, reconciliation, trace, what-if, coverage and document import. Full ASC-10/live AI acceptance remains open. Static read-only file view (`render`) implemented early on branch `asot-core`; write-back remains a future candidate.
- v0.4: constrained executable behavior and reconciliation.
- v0.5: agent adapters, provenance and approval boundaries.
- v0.6: independent x86-64 kernel research track, staged conformance against Linux-backed model services; see ADR-0009.
- v1.0: research release contingent on measured acceptance criteria.

Acceptance is governed by [Challenge Suite v0.3](ASOT_CHALLENGE_SUITE.md), including the semantic adoption gate. No dates or performance guarantees. Compare with plain files plus Git for task completion, stale references and recovery correctness before expanding scope.

Integrated semantic import candidate: deterministic UTF-8 vertical slice and optional local AI planner. Remaining ASC-10 gates: independent conflict/identity oracle, multi-authority approvals, schema governance, PDF/DOCX/OCR, live AI evaluation and coverage/what-if engine. Do not mark ASC-10 complete until its full oracle passes.

AI integration: provider-neutral proposal exchange and local MCP bridge for Codex/Claude Code; live acceptance pending. Human-controlled commit remains outside the agent tool allowlist.

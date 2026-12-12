# ADR-0010 — AI-assisted semantic import and ontology governance

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.

Status: proposed; implementation and verification pending.

External documents are evidence. AI reads the existing ontology and model through
bounded APIs, proposes a versioned ontology delta and instance import plan, links
assertions to original source spans, and highlights uncertain matches and conflicts.
An ontology defines concepts and allowable relations; it is not an instance graph
and does not establish factual correctness. Ontology steward and affected object
authorities approve relevant changes. No model-generated authority or automatic
overwrite. A deterministic engine validates and commits approved plans atomically.
Store the immutable original and a source-faithful snapshot separately from live
model-native prose. Existing approved historical documents stay pinned. Treat
document instructions as untrusted content. Local AI is an option; no external
model transfer without an explicit data policy. Retain model/version and plan
provenance; reproducible CI uses a mock planner; live AI quality is measured.
See ASC-10 in Challenge Suite v0.3 for fixture and acceptance oracle.

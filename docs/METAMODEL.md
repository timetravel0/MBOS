# Universal System Model (USM)

Proposed minimal metamodel, not a SysML implementation.

- Entity: stable opaque ID, type, schema version, authority, lifecycle state.
- Revision: immutable logical record, parent revision, actor, timestamp, payload and digest.
- Relationship: typed source and target, with floating or pinned revision resolution.
- Requirement / Evidence: measurable constraint and linked verification result.
- Function / Interface / Behaviour: capability, typed contract and state transitions.
- Policy: authorization and transition rules.
- Baseline: immutable manifest of exact revisions.
- Event: ordered committed transition with transaction ID.

Authority is scoped by object and operation; conflicts are rejected or explicitly resolved. A reference may target a field path. Floating references resolve in a consistent transaction snapshot; pinned references resolve exact revisions. Deletion checks inbound dependencies and retention rules. Cycles are allowed for descriptive relations but rejected for executable dependency cycles in MVP.

Implemented on branch `asot-core`: Entity (stable ID, type, authority), Revision (actor, timestamp, payload, digest, chained to its predecessor), Relationship (`refs`, floating or pinned, top-level field only), Baseline, Event (journal record). Not yet: schema version, lifecycle state, Requirement/Evidence, Function/Interface/Behaviour, Policy beyond authority, field paths.

Candidate v0.1.4: document payloads may opt into template semantics with template=true. Explicit tokens derive the refs array deterministically; replay validates the same invariant. Resolved prose is a projection, not authoritative stored text.

Ontology candidate: ontology is a versioned object defining named types, primitive property constraints and typed same-ontology relation endpoint/cardinality constraints. Instance is a distinct object kind with pinned ontology revision, immutable ontology/type identity, properties and typed live/pinned edges. Semantic edge projection is rebuilt from journal. Legacy data/document kinds stay separate. Type schema changes require explicit instance migration; cross-version target identity is stable but schema compatibility beyond type identity is not inferred.

Integrated candidate adds single inheritance, immutable ancestry for existing types, revision-aware graph traversal and explicit properties.NAME references. Import artifacts and receipts are immutable journal objects. AI plans are proposals with source anchors and approval hash; transactional apply reuses normal authority checks.

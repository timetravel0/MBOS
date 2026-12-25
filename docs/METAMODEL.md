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

## What the ARM64 system has of it

Entity: stable identity, optional type, owner; no life-cycle state. Revision: time, principal, source,
reason, digest, chained to the record before. Relationship: named by the user, live or pinned, from a
field of a document to a whole document; a link cannot reach a field of its target, and cycles are
allowed. Baseline and Event (the journal record). A type is a revisioned object that says which fields
its entities have, of which kind and which are required; an entity keeps the revision of the type it was given
([ADR-0023](adr/0023-arm64-types-over-ipc.md)).

Not there: Requirement and Evidence, Function, Interface and Behaviour as elements of their own; relation types
with allowed ends; inheritance; text computed from other objects; a check of inbound links on deletion (the
Trash keeps the object). What the [ROADMAP](ROADMAP.md) lists as missing has precedence.

The removed Linux profile (tag `linux-final`) had templates, an ontology with typed relations and single
inheritance, and imports proposed by an AI provider; the text about them is in this file at that tag.

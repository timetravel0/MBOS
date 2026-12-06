# Model Engine contract: ASOT, Traceability, Impact Analysis

Owner priority: Every Model is Traceable. Every Change has an Impact.

One authoritative journal, replaceable projections. Stable identity, immutable
content revisions, typed relations and versioned schemas. No separate graph
database. Semantic traceability and impact analysis are OS services, not PLM apps.

## Acceptance requirements

- T01: trace outgoing and incoming property, schema and restoration links with
  exact source revision, reference mode, resolved target revision and actor.
- T02: replay an exact journal head; a live edge resolves at that historical
  baseline, a pin remains fixed. Missing baselines fail; never substitute latest.
- T03: mediate every endpoint and every traversal; no hidden IDs, counts,
  paths or names. Per-object policy must be real at the service boundary.
- T04: record authenticated actor, source/provenance, reason, trusted time and
  approval/outcome where applicable. Legacy records must not invent missing data.
- I01: preview a candidate without mutating authoritative state, validate its
  schema and revision preconditions, report direct/transitive potential impact.
- I02: bind review to exact candidate, verified head, authenticated principal
  and policy generation. Recheck under the same serialized commit boundary.
  Independently authenticate/authorize approver, consume one-use approval.
- I03: distinguish live dependencies from pins, schema bindings and provenance.
  Cycles and diamonds must terminate and deduplicate. A dependency is potential
  impact, not a computed value or proof of incompatibility.
- I04: evaluate semantic constraints and derived values before governed commit;
  explain conflicts and affected models. Atomic multi-object changes and
  provenance must survive recovery. No silent partial application.
- I05: exercise through independent native clients and graphical OS workflows,
  include hostile clients, stale approvals, reboot and crash acceptance.

A preview filtered to caller visibility is not a complete global impact report:
a trusted governance service must assess global constraints without leaking
protected information. Core query helpers are not access-control enforcement.
Time-based history, durable provenance/approval and complete historical graph
queries require subsequent implementation. See ROADMAP for verified status.

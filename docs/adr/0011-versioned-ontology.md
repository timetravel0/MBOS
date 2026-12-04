# ADR-0011 — Versioned ontology objects
Status: implemented candidate, CI pending.
Define ontology and instance as distinct journal kinds to avoid retroactively
interpreting old data. Validate new schema and instances during apply/replay.
Each instance pins a schema revision; ontology and type identity cannot change.
Relations use named endpoint types, outgoing cardinality and optional revision
pin. Separate derived semantic_edges table participates in verification/replay
and live reverse impact. Units are metadata; no automatic unit conversion or
cross-ontology inference. Schema 4 gets an additive projection; older engines
cannot understand new journal kinds, so no downgrade. Global schema publishing
policy and full typed traversal are future work. Current declared actor is not
authentication. No AI calls or automatic authoritative changes.

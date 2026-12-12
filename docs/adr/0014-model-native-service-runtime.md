# ADR-0014 — Protected projections and first model-native service lifecycle

Superseded by [ADR-0026](0026-arm64-only.md) (2026-12-12): the profile this decision applies to was removed; the code is at tag `linux-final`.
Status: implemented candidate; new CI evidence pending.

Extend the dedicated Linux reference monitor, not legacy HTTP/ModelFS.
Administrators provision ontology/instance/document objects through the broker.
Restricted readers can render a current document only if every referenced scalar
field's resource is granted. Deny historical pins, nested fields, raw typed data
and graph/export queries to restricted clients until their mediation is implemented.
No implicit grant through a relation. Explicit literal document contents are the
administrator's classification responsibility. Policy grants apply to current
resource identity; data already disclosed cannot be recalled.

Service definitions are journaled desired state with fixed UID, dependencies,
boolean desired running. Preview validates the DAG and reports transitive dependents.
Commit requires the exact preview head and expected revision; durable intent
precedes effects. Explicit reconciliation starts/stops actual fixed built-in
worker processes under separate UIDs, no arbitrary executable or shell command.
Observe via child liveness; process running is not service health. Invalid stop
of a required dependency is rejected. Broker restart reconciles desired state.
Linux parent death signal prevents orphan workers within the tested threat model.
Worker UID range 61000–61999 is reserved for isolated test VM only. No host
account provisioning, network namespace, seccomp, device isolation, resource
quotas, general application sandbox, authenticated multi-authority or production
deployment claims. Root remains trusted. Root-owned executable and trusted
directory ancestry required; shared UID and local denial of service remain limits.

The acceptance fixture uses actual demoted UIDs, protected scalar/document
projection, dependency-aware process start/stop and restart. This is a narrow
ASC-08 precursor, not complete OS differentiation acceptance.

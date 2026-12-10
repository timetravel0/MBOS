# ADR-0023: Types and typed entities over the ARM64 model service

Status: accepted (arm64-native, applications step 6). Context:
[applications design](../superpowers/specs/2026-12-08-asot-applications-design.md) step 6,
owner decision D2 (the M3 constraint subset only).

## Decision

1. **Three requests** expose what the core already supports (journal tags 5 and 6, M3):
   `DefineSchema { id, base, schema }` makes an object a type or revises its definition;
   `BindSchema { id, base, binding, properties }` makes an object an entity of a pinned
   type revision, or moves it to another revision of the same type, with its whole field
   map; `ReadSchema { id, rev }` reads a revision's definition. The listing marks types
   (`Entry::is_type`, a flag bit beside `trashed`).
2. **Who may**: the same rule as `WriteProperties`. Only a broad channel that may write
   the object may define or bind; an object-scoped channel (the Editor) is refused, so a
   delegated writer cannot change what an object is. Binding also needs read access to
   the type. No separate grant: types are ordinary versioned objects, and a separate
   "schema administrator" grant has no user or principal to give it to yet (one desktop
   user, principal-wide grants; P0 ACL is still open).
3. **Checks before commit**: `preview::validate` (authorization, visibility of every
   reference, the store's rules) runs before the commit, as for fields. The store refuses
   without mutation: an empty definition, fields on a type, a type on a type, a binding
   that is not pinned or not to a definition, a change of type identity (also through
   restore), unknown fields, wrong kinds and missing required fields.
4. **Migration is explicit**: an entity keeps the type revision it pinned. Moving it to a
   newer revision is a `BindSchema` with the same type id; one that does not fit is
   refused and names nothing; Documents computes and shows the failing fields first.
5. **Search by field**: a search `key:value` also matches objects whose current field
   `key` contains `value` (text, case-insensitive), equals it (number, link object id) or
   is yes/no. It is a union with the name and text search, over readable objects only,
   with the listing's existing bound.

## Limits

Schemas hold at most `MAX_PROPERTIES` rules with valid keys; the kinds are text, number,
yes/no and link; "required" is the only constraint (D2). Requests reuse the existing
message size and projection budget.

## Consequences

- Residual: any broad writer may define or retype any object it can write.
- Residual: constraints beyond kind and required (ranges, patterns, link targets of a
  given type) are not enforced.
- Link search ("links to X") is answered by Details' "Used by" through `Trace`, not by
  the search field.

# Native operating-system acceptance scenarios

These are acceptance goals, not implemented-feature claims. ROADMAP is the
sole source of verified status. Business examples are semantic fixtures only.

| ID | User goal | Acceptance behavior |
|---|---|---|
| OS01 | Start and shut down | Boot, clean shutdown, restart with same data |
| OS02 | Create a note | Mouse-driven new object, name and text, save, reopen after reboot |
| OS03 | Organize information | Rename, search, group, move and restore objects without losing identity |
| OS04 | Edit a document | Independent editor, text input, version history, undo or restore |
| OS05 | Share information | Two isolated apps read same authorized object; update visible without copying |
| OS06 | Use desktop | Move/resize windows, focus, menus, clipboard, keyboard accessibility |
| OS07 | Run applications | Install, launch, switch, close, update and remove an app |
| OS08 | Manage resources | Inspect processes, memory, storage and devices; stop a runaway app |
| OS09 | Configure system | Change a setting through authorized interface, persist, roll back |
| OS10 | Protect information | Distinct identities, scoped rights, deny unauthorized reads/writes |
| OS11 | Recover | Crash or interrupted update preserves valid committed state or fails closed |
| OS12 | Exchange information | Import/export ordinary text/files, controlled network access; a file (text or binary) becomes a model object and is exported identical |
| OS13 | Use AI | Propose a scoped action; show impact; approve independently; audit outcome |
| OS14 | Efficiency | Measure footprint, memory, boot and latency; investigate meaningful regressions without arbitrary size gates |

First vertical slice: OS02 + OS05 + OS10 + OS11. A generic Object Explorer
and text editor should operate on the same durable object API, rather than
a budget dashboard. Start with bounded text records and stable IDs, then
names/collections and search. No new database, business application,
generalized ontology editor or additional driver before a real need.
Keep existing scalar fixtures in acceptance as regression coverage.
Do not mark a scenario complete without executable end-to-end evidence.

| OS15 | Trace information | Follow a model's sources and consumers in both directions; reconstruct an exact historical baseline; deny hidden endpoints |
| OS16 | Review a change | Preview direct/transitive live impact before commit, preserve pins, refuse stale or altered approvals, record attributable outcome |
| OS17 | Work with typed information | See and change an object's fields and links, see what uses it and what a change affects, create typed entities; never reveal hidden objects |

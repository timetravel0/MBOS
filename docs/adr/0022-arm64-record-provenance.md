# ADR-0022: Time and provenance on every ARM64 journal record

Status: accepted (arm64-native, applications step 2). Context:
[applications design](../superpowers/specs/2026-12-08-asot-applications-design.md) step 2,
owner decision D5.

## Decision

1. **Every record `modeld` appends carries a stamp**, `store::Stamp`:
   - `time`: nanoseconds since the Unix epoch (UTC), read from the service's wall clock
     (`vibe_rt::time::wall_clock_ns`, the kernel RTC driver) at commit, or 0 when the
     machine has no clock;
   - `anomaly`: set exactly when `time` is earlier than the time of the previous dated
     record (time 0 is never an anomaly and is not a reference);
   - `source`: one of `desktop`, `editor` (an object-scoped channel), `restore` (a
     `Restore` request), `system` (the guide) or `import:<file name>`;
   - `reason`: the user's own words, one line of at most 128 bytes, or empty.

   Time, anomaly and every source except `import:<file name>` are chosen by the
   service. A client can only send `Request::Note { source, reason }`, which applies to
   the very next request on its channel (like `Append` parts): the source may only be
   empty or `import:<file name>`, and is used only by a `Create`. Notes need a write
   channel. A refused request spends its note.

2. **A clock that goes backwards never stops a commit (D5).** The record keeps the time
   as read and is marked; it is never refused, reordered or given an invented time. The
   next record is compared with the marked one (the previous dated record), not with the
   largest time seen.

3. **Journal format.** A stamped record body is `principal, 0x80, time u64, anomaly u8,
   source, reason, kind, change`. A body without the `0x80` byte is a record written
   before this decision: replay accepts it only while no stamped record has been
   applied, so old journals keep opening and continue stamped. `Store::check` refuses on
   commit and on replay an anomaly mark that does not match the times, an invalid source
   or reason, and an unstamped record after a stamped one.

4. **Projection and replies.** A revision keeps the stamp of the record that made it
   (`None`, shown as "time not recorded", for older records; never invented).
   Attribute changes (`Set`) are stamped in the journal but make no revision.
   `RevInfo` carries the stamp; a history reply drops its oldest entries to fit one
   message (`proto::fit_history`).

## Trust statement

The time is attributable, not authenticated: under QEMU the RTC is the host clock, and
on hardware a local administrator can set it. It is not a signed timestamp and proves
nothing to a third party. The source is attributed by the service from the channel and
the request kind, except the imported file name, which is the client's claim. Principal
attribution is unchanged (from the channel's binding).

## Consequences

- A backup restore replaces the journal byte for byte and writes no record of its own;
  it is logged on the serial console. Recording it in the restored journal would
  change the backup's chain head.
- The Editor's saves are stamped `editor` without a reason: the patched upstream Editor
  has no reason prompt (residual; Documents asks for one).
- Journals written by this version are refused by older `modeld` binaries.
- Viewing the past at a date (step 5) relies on these times, with the trust limits
  above.

## Amendment (applications step 5): viewing the past at a time

`Request::AsOf { id, time }` answers which revision of `id` was current at `time`, its
name then, and where each link of that revision led then (pinned: its revision; live:
the revision current at `time` in the target), with the earliest dated time. "Current at
`time`" follows journal order: the revisions before the first one dated after `time`
(undated and clock-less ones count as earlier; a revision marked as an anomaly stays
where it was committed). A time before the first dated record answers revision 0, never
the latest state. Any channel that may read the object may ask (the same `may(Read)`);
a hidden link target refuses the whole answer, as `ReadProperties` does.

Cost: no replay. Revisions are immutable and carry their stamps, so the answer comes
from the projection in time linear in the object's and its link targets' revision and
name counts, and the reply is bounded by `MAX_PROPERTIES` links. To make names
answerable, an object keeps the history of its names (`Object::names`, charged to the
projection budget per rename). Text, fields and provenance of that revision are read
with the ordinary requests and the revision number. This replaces the design's
`replay_at` snapshot, which would hold a second whole store in memory per question.

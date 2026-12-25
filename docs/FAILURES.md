# Failure log

Faults found by using MBOS, newest first: what one sees, not what was meant. A checked list is not a working
system, so this page is linked from the README as prominently as the features. **Open** ones are in the source
and in the release; **fixed in the source** ones are still in the published release, `v0.5.0-research.1`.

Found something? [Open an issue](https://github.com/timetravel0/MBOS/issues) with what you did, what you saw and what you expected. It
gets a line here, whoever is right.

| Found | What one sees | By | State |
|---|---|---|---|
| 2026-12-25 | Approvals says the day and the hour of a decision and not the **year** | the [scoreboard](SCOREBOARD.md), asking who approved what and when | fixed in the source |
| 2026-12-25 | On a Raspberry Pi 4, emulated, MBOS starts and says nothing: the kernel does not translate the addresses of the device tree | a try with the published release ([hardware](HARDWARE.md)) | open, a need |
| 2026-12-25 | After a value changes, the same figure written in the **text** of a document stays as it was, and nothing says so. In the quickstart: "rounded up to 190" | the scoreboard | open: MBOS links fields, not words ([limits](LIMITS.md)) |
| 2026-12-25 | What limit-check wrote stays when the value changes again: "NOT MET: 170" beside another number, until it is started again | the first [program from outside](PROGRAMS.md) | open, a [need](ROADMAP.md#needs) |
| 2026-12-25 | With Documents open, add a person in People, then share: "No other person has an account" | an agent reading as a newcomer ([audit](maturity-audit-se.md), F8) | fixed in the source; until the release, open Documents again |
| 2026-12-25 | The question before a change says that pinned documents are not affected, and not which | the audit, F5 | fixed in the source |
| 2026-12-25 | At 1280×800 the title of a document is cut: "Battery c…" | the audit, F15 | open |
| 2026-12-25 | An empty MBOS starts with a guide in Italian under an interface in English | the audit, F17 | open, a need |
| 2026-12-24 | One test of the unmodified upstream kernel (`second_woken_thread_preempts_once_due`) fails now and then: 3 of 39 runs since 20 December. Always the first of its rounds, where a thread wakes about 12 ms late, against 2.4 to 2.9 ms in the runs that pass | CI ([ROADMAP](ROADMAP.md)) | open: three delays so alike do not look like a busy runner, as was thought at first. Not studied, not reported upstream yet, the test not changed |
| 2026-12-24 | The Editor saves without naming what follows | the walk before the launch | open, [issue 29](https://github.com/timetravel0/MBOS/issues/29) |
| 2026-12-24 | Thread shows two buttons, Impact and Back, that never do anything | the walk before the launch | fixed in the source by a [contribution from outside](https://github.com/timetravel0/MBOS/pull/31), the first |

What independent reviews found before a merge is in the [decision records](adr/) and the ROADMAP. No systems engineer
has used MBOS yet: this page is short for that reason too.

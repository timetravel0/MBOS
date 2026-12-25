# Maturity audit: MBOS read by a systems engineer

Made on 2026-12-25 for the [work order](opus-prompt-maturity-se.md). Part 1 is the state found at commit
`1021843`, before any change: the baseline. Part 2, added at the end, says what became of each point.

**Who the reader was.** An AI agent reading in the place of a systems engineer who has never seen MBOS, and
a script working the mouse and the keyboard of the real desktop in QEMU. No systems engineer took part.
The times are measured; what a person would feel is not.

## Part 1. Baseline

### Time to first success

First success: the question that names what a change affects is on the screen. Machine: x86-64 Linux in
the cloud, 2 processors, ARM64 emulated, QEMU 8.2.2. The script does not stop to read.

| Path, as documented in the README | To the desktop | To first success |
|---|---|---|
| One paste, published release, kitchen renovation | 4 s of download, then 0.4 s | 15.8 s after the start, about 20 s with the download |
| From source, fresh clone, no toolchain on the machine | 238.9 s | about 254 s: the steps in the desktop were timed on the first path (15.4 s), not again |

So the machine was never the obstacle. What stood before first success was reading: 567 words of README before
the first command, and an example in another language.

### Friction log

Severity: **high**, an expert stops or loses trust; **medium**, must guess or go and look; **low**, is slowed.

| # | Severity | What the reader meets | Fix in |
|---|---|---|---|
| F1 | high | The only example is a kitchen renovation in Italian (`importo`, *Budget cucina*). Nothing looks like systems engineering: no requirement, no parameter, no interface document | M1 |
| F2 | high | No page says how MBOS relates to PLM, requirements or SysML tools; the prior-art page is two paragraphs. An expert asks this first | M2 |
| F3 | high | The metamodel page says "the integrated model adds single inheritance", templates and AI plans: all removed with the Linux profile (ADR-0026). The code has none of it | M2 |
| F4 | high | Theory first: the problem, the idea and a diagram come before the first command | M1 |
| F5 | medium | The question before a change says "documents that pin a revision are not affected" and does not say which; it says nothing of followers that require approval. One must cancel and scroll Details | M1, M3 |
| F6 | medium | ASOT, journal, live, pinned, governed, principal are used without a gloss; none is mapped to configuration item, baseline, change request | M2 |
| F7 | medium | Limits are in five places (README, release notes, usage, threat model, roadmap); sizes only in the code and the manual | M2 |
| F8 | medium | With Documents open, adding a person in People and then sharing says "No other person has an account (People adds one)". It is false: a defect | M3 |
| F9 | medium | Some refusals show internal names, such as `Not accepted (Unavailable)` or `NotFound`; "Not allowed for this app" does not say what to do | M3 |
| F10 | medium | No script answers `--help`: `run.sh --help` starts to stage a build. `run.sh` proposes `--kbd it`, a layout that does not exist (only `us` and `fr`) | M3 |
| F11 | medium | On Debian and Ubuntu, QEMU comes without a window unless `qemu-system-gui` is installed; `boot.sh` does not look (known behaviour of the packages, not reproduced here) | M1 |
| F12 | medium | Nobody marks the followers of a changed value for review (suspect links), and nothing says that they are not marked | M2 |
| F13 | medium | The documents rot in silence: CI checks format and the place of status, not commands or links | M3, M5 |
| F14 | medium | Release unsigned; the signing commands were never run; what `research` means in the version is not said | M4 |
| F15 | low | At 1280×800 the title of a document is cut ("Budget c…") and *Affects* and *Pinned* are below the fold of Details | M3 |
| F16 | low | Details says "user 1000" for the person who is logged in | M3 |
| F17 | low | The built-in guide is in Italian while the interface is in English | M3 |
| F18 | low | Thread shows two buttons that never do anything (issue 27) | M4 |
| F19 | low | To see the numbers of the tests one must read a 99 KB roadmap | M4 |

Not friction, and worth keeping: the download checks itself; the desktop is up in under a second; the question before
saving is understood without theory; comparing a baseline with now shows the changed value and the links that moved.

### Divergences between the work order and the repository

- The work order asks for command help ("CLI help"). MBOS has no command line program: it was removed with the Linux
  profile and "is not coming back" (ADR-0026, issue 1). It is a desktop. The commands a reader meets are the scripts
  that start, build and test it: M3 is applied to them, and to the words on the screen.
- The work order gives `52c0be6` as the state of master; the work started at `1021843`, which adds the work order itself.
- A change waits from outside for issue 27: pull request 31.

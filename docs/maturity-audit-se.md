# Maturity audit: MBOS read by a systems engineer

Made on 2026-12-25 for the [work order](https://github.com/timetravel0/MBOS/blob/cd7f30ac5a4275f09ae7d36519575937dd5a3934/docs/opus-prompt-maturity-se.md). Part 1 is the state found at commit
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

## Part 2. After the work

### Time to first success

Same machine, same measure, by `arm64/walkthrough.py`. The path is now the engineering example, and the
script makes a baseline before the change, which it did not in part 1.

| Path | First success |
|---|---|
| Quickstart from a clean clone and an empty download directory, three runs | 17.1 s, 16.7 s, 17.3 s, download included |
| The same with a pause of 10 s before each action, to leave time for reading | 88.4 s |
| The same on GitHub's runner, which has nothing of MBOS (no pause) | 17.3 s |
| On the build of this work, on GitHub's runner (no download, no pause) | 15.9 s |

Budget: 300 s. The clone was of a local copy; a shallow clone from GitHub adds the time of the network. QEMU was
installed already; installing it is not counted, here as in part 1. The pause is a margin, not a measurement of a person.
Words of README before the first command: from 567 to 156.

### Friction log, closed or carried

| # | Outcome | Evidence, or what remains |
|---|---|---|
| F1 | closed | `arm64/se-example`: REQ-014, a parameter, four documents, in English |
| F2 | closed | [Comparison](COMPARISON.md), with the sources read |
| F3 | closed | [Metamodel](METAMODEL.md) rewritten against the code |
| F4 | closed | the README has the commands after 156 words, the idea after the gesture |
| F5 | closed in the source, **residual medium** in the published release | the question names pins and followers that require approval (walkthrough `--approval`, desktop test). `v0.5.0-research.1` has the old text until the next release; the quickstart says so |
| F6 | closed | [Glossary](GLOSSARY.md); live, pinned, baseline and journal explained at first use in the README |
| F7 | closed | [Limits](LIMITS.md); its sizes are compared with the code by `arm64/docs-test.py` |
| F8 | closed in the source, **residual low** in the published release | the list of persons is read again at each sharing; the walkthrough adds a person with Documents open. The quickstart says to open Documents again |
| F9 | closed in the source | no internal error name is left in the messages of Documents, Approvals, Baselines, Transfer, Agent grants and Thread. Each message was read, not each provoked |
| F10 | closed | every script answers `--help`, tested; the false layout is gone |
| F11 | closed | `quickstart.sh` looks for a window system in QEMU and names the package. The check was not tried on a machine without it |
| F12 | **residual medium** | suspect links do not exist. Said in the quickstart, glossary, comparison and limits |
| F13 | closed | `arm64/docs-test.py` and the walkthrough run in CI at each push |
| F14 | closed up to the key, **residual medium** | the signing script was tried with a throwaway key, refusals included; the owner's signature is missing |
| F15 | **residual low** | the question names what was below the fold; the title is still cut at 1280×800 |
| F16 | closed in the source | "you" for oneself; other persons still appear as "user N" |
| F17 | **residual medium**, raised from low | the built-in guide and the kitchen demonstration are in Italian, and the collection of the example is labelled "Guida". Not on the path of the quickstart; anyone who starts an empty MBOS meets it |
| F18 | closed in the source | pull request 31, from outside, removes the buttons; merged after the kitchen thread was walked again without them |
| F19 | closed | [Testing](TESTING.md) says what each suite shows; the last numbers are one entry at the end of the ROADMAP |

Residuals that no document can close: no systems engineer has tried it; macOS, Apple Silicon and Windows were not tried; the
reviews are by agents.

### Claims of the front door, checked

Read one by one in README, QUICKSTART, GLOSSARY, COMPARISON and LIMITS. "Fixed" says what was wrong before.

| Claim | How it was checked | Result |
|---|---|---|
| Names what follows before saving | walkthrough, step 5; screenshot looked at | kept; "in Documents" is said, the Editor does not ask |
| A live link follows, a pinned one keeps | walkthrough, step 6; host tests | kept |
| A baseline keeps the exact revision of every document one can read, can be compared and restored | walkthrough; `asc_06`; acceptance | kept |
| "Every change is traceable: who, when and with what authority" (old README) | records hold person, time, source, reason; no authority | fixed: "who, when, from which program, and why if a reason was given" |
| "The journal is hash-chained, so tampering is detectable" (old README) | `asc_06_baselines_and_tampering`; threat model | fixed: a change in the middle is found; a cut end or an older copy is not |
| A document that requires approval changes only through a proposal another person reads whole | acceptance, desktop test | kept |
| "Single inheritance", templates, AI import (old metamodel page) | not in `arm64/` | fixed: removed from the page |
| Documents, links, history, baselines, approvals are in one encrypted file | ADR-0034; acceptance looks for the text on the disk | kept; "everything" was too much, files in Home are outside |
| Nothing is computed or checked against a requirement | no such code; the Challenge Suite reports it missing | kept |
| Sizes in LIMITS | compared with the constants by `docs-test.py` | kept |
| Release rebuilt with the same bytes on two x86-64 Linux machines | ROADMAP; `v0.5.0-research.2` built twice on one more, kernel identical to the published one | kept |
| 10,000 synthetic objects | `asc_02_large_graph` | kept |
| What other tools do | the maker's own page, linked; not tried | attributed |
| "MBOS knows what your information means" (first line) | a motto: types, fields, links and approvals are recorded; no meaning is interpreted | kept as the owner's motto; the next paragraph and "What MBOS is not" say what it does |

Promises not kept that remain on the front door: none known.

### The amendment: M6 to M8

Added on the same day, after the owner's amendment; what was finished was not done again. Checked in the same way.

| Asked | What there is | How it was checked |
|---|---|---|
| A scoreboard with method, raw times and losses | [Scoreboard](SCOREBOARD.md): five measures of nine better in MBOS, three in the folder of copies, one divided; six standing losses | `scoreboard.py` on real `.docx` and `.xlsx` files, opened also with two other libraries; the walkthrough on the published release. PLM tools not run: their makers' pages, linked |
| One source of facts, and a check that fails | `project.json`, `arm64/facts.py` | made false on purpose, one at a time or together: a test count, a download size, a tier of support, a link. Each was reported and the exit status was 1 |
| A status table with limits | README, generated | compared with the ROADMAP for what is planned |
| Verify the host before anything is downloaded | `quickstart.sh --verify` | run on x86-64 Linux; the other answers with a false `uname`; ARM64 Linux in CI |
| A demo only if it works | `arm64/demo.py`, once a week in CI, five kept | made; blocked when the pinned link of the example was made live on purpose; the sixth oldest deleted |
| A failure log | [Failures](FAILURES.md), linked from the README | each line has its source |
| The path to a board | [Hardware](HARDWARE.md) | no board was reachable. GICv2 and a start at EL2 tried in emulation; an emulated Raspberry Pi 4 reaches the shell with a corrected device tree. **Residual high**: nothing has run on real hardware |
| An example outside the core, on a contract, pinned | [Programs](PROGRAMS.md), limit-check | started on the desktop, its proposal read and approved, in the demo check |

### The gate

| Condition | Result |
|---|---|
| Time to first success at most 5 minutes | met: 17.3 s at worst, 88.4 s with pauses |
| Friction log closed, or carried with its severity | met: F5, F8, F12, F14, F15, F17 carried |
| No unkept claim on the front door | met, as read by an agent |
| Comparison, limits and glossary present | met |
| Scoreboard with its losses, linked beside the comparison (M6) | met |
| A stale fact is found; status table and verify mode (M7) | met |
| The demo is blocked when it does not work; failure log; an example on the contract (M8) | met; the real hardware part is a declared residual |

The gate of the work order passes. It does not say that systems engineers will value MBOS: it says that they can now judge it.
Promotion stays closed until the owner opens it.

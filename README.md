# MBOS — Model-Based Operating System

**Your operating system stores files. MBOS knows what your information
means, what it depends on, and who approved it.**

**For systems engineers:** put a requirement, a design parameter and the documents that use it in
one place, link them instead of copying the number, and see what a change affects *before* saving
it. Baselines, traceability and approval are there for every document you make, because they belong to the
system and not to one application. MBOS is a **research prototype** to try and to judge, not a PLM, a SysML tool or
production software: [limits](docs/LIMITS.md) · [comparison with the tools you use](docs/COMPARISON.md) ·
[measured scoreboard, losses included](docs/SCOREBOARD.md) · [failure log](docs/FAILURES.md).

![MBOS asks before saving. The capacity of a drone's battery is being changed to 170: the change can
affect Power budget and Endurance test plan directly, System design description in two steps;
documents that pin a revision are not affected.](docs/assets/quickstart-impact.png)

<sub>Real capture of the desktop in QEMU, at step 5 of the quickstart.</sub>

## Quickstart

Needs git, curl, Python 3 and [QEMU](https://www.qemu.org/download/) 8 or later (`brew install qemu`, or
`sudo apt install qemu-system-arm qemu-system-gui`), on macOS or Linux. Nothing is compiled:

```sh
git clone --depth 1 https://github.com/timetravel0/MBOS.git && cd MBOS
bash quickstart.sh
```

`bash quickstart.sh --verify` first says how far your computer is supported, and downloads nothing.
A desktop opens in a window, with a synthetic drone in it: requirement REQ-014, the battery
capacity it constrains, and four documents that use it.

1. Open **Documents** (launcher, bottom left) and create the first account: any name, any password of
   8 characters or more. A recovery key is shown once; write it down if you will keep the documents.
2. Press **Ctrl+H**, type `PDR`, press Enter: a **baseline**, the exact revision of every document.
   Close that window.
3. Click `capacity_wh = "190"` under Details, write `170` in the box below, press **Set**. **Before
   saving, MBOS names the documents that follow the change.** Press **Set** again to save.
4. Press **Ctrl+H** and choose **What differs now**: one value changed, two documents follow it, and the
   interface document agreed with the supplier still keeps the old revision, because it is *pinned*.

Each step with what you should see, and what to try next: **[docs/QUICKSTART.md](docs/QUICKSTART.md)**.

## What works today

<!-- generated from project.json: python3 arm64/facts.py --write (status) -->
| Area | State | Limits |
| --- | --- | --- |
| Documents with revisions, fields, live and pinned links | **shipped** | 64 MB in all, 1 MB each; no units, no formulas, no check against a requirement |
| Impact named before saving | **shipped** | in Documents only, not in the Editor; followers are not marked for review; beyond 256 none is named |
| Baselines: make, compare, restore | **shipped** | always everything you can read; a baseline itself is not approved |
| Approval by another person | **shipped** | one approver, one document at a time, no roles, no legal signature |
| Persons, login, encrypted documents | **shipped** | one person at a time; not audited; files in Home are not encrypted |
| Agents that propose and never approve | **shipped** | a script without an AI model; no sandbox |
| Pins and required approvals named in the question | **in progress** | in the source, not in the published release |
| Programs from outside the core | **in progress** | in the source, with [one example](docs/PROGRAMS.md); one document for each agent; built with the system, not installed |
| Signed release | **in progress** | prepared; the published prerelease has checksums only |
| Real ARM64 hardware | **planned** | QEMU only today; [what is missing](docs/HARDWARE.md) |
| Followers marked for review (suspect links) | **planned** | nothing today: compare with a baseline |
| Several persons at once, a server, exchange with CAD, PLM, ReqIF or SysML tools | **not planned** | use the tools that do it: [comparison](docs/COMPARISON.md) |
<!-- end -->

*Shipped*: in the published release, tested in the emulator. *In progress*: in the source or prepared. *Planned*: a
[need](docs/ROADMAP.md#needs) without a date. What went wrong: [failure log](docs/FAILURES.md).

## The idea

```text
Battery capacity, revision 2 (190 Wh)  ◄── Power budget     live link: follows
                                       ◄── Battery ICD      pinned to revision 2

Battery capacity, revision 3 (170 Wh)  ◄── Power budget     the same link now leads to revision 3
                 revision 2            ◄── Battery ICD      still revision 2, as agreed
affected   =   Power budget, and what follows it in turn
```

- **Documents link to information instead of copying it.** A *live* link follows the current
  revision; a *pinned* link keeps the one that was agreed.
- **Impact before change.** Documents asks before saving and names what follows, directly and through
  others. It says what depends on the value, not whether the value is right.
- **Every change has a history.** Who, when, from which program, and why if a reason was given. Every
  revision stays, a date in the past can be looked at, an old revision comes back as a new one.
- **Baselines** keep the exact revision of every document under a name; compare one with now, or restore it.
- **Approval, when you ask for it.** A document that requires approval changes only through a proposal
  that another person reads whole and approves.
- **An agent proposes and never approves.** Today's agent is a script, without an AI model.

In the terms of configuration management: a document is a configuration item, and
[the glossary](docs/GLOSSARY.md) says where MBOS means less than the usual word.

Documents, links, history, baselines and approvals are kept in one append-only file, the *journal*,
encrypted, each record chained to the one before by its hash. What the applications show is rebuilt from
it. Ordinary files in Home are outside it.

![The same idea on another example, a kitchen renovation with texts in Italian: a budget goes from
50000 to 60000, a question names the two documents that follow it, the report's link leads to the new
revision and the contract stays pinned.](docs/assets/mbos-hero.gif)

<sub>Real capture, cut and enlarged; captions added below the picture. The example is the kitchen
demonstration of the release.</sub>

## What MBOS is not

- **Not a PLM, requirements or SysML tool**, and no standard is implemented. Nothing is computed or checked
  against a requirement; followers are not marked for review. [Comparison](docs/COMPARISON.md).
- **Not production software and not a security product.** Not audited. Files in Home are not encrypted,
  programs have no sandbox, the desktop is trusted to say who is logged in.
- **Not its own kernel:** a pinned upstream ARM64 kernel and desktop, [vibeOS](docs/ARM64_INTEGRATION.md).
- **ARM64 only, in QEMU only.** Never tried on real hardware.
- **Not signed yet:** the published prerelease has checksums and no signature.
- **Not a claim that its mechanisms are new.** The hypothesis is that putting them under every application
  gives measurable benefits; that is not shown yet.

[All the limits, with sizes](docs/LIMITS.md).

## Other ways to start

The published release without cloning, with the kitchen renovation (texts in Italian). About 35 MB,
every file checked:

```sh
mkdir mbos && cd mbos && v=v0.5.0-research.1
curl -fL --remote-name-all "https://github.com/timetravel0/MBOS/releases/download/$v/"{SHA256SUMS,boot.sh,LICENSES.txt,RELEASE_NOTES.md,"mbos-$v-arm64.spdx.json","mbos-$v-arm64-"{kernel.bin,system.img,demo.img}} &&
  shasum -a 256 -c SHA256SUMS && bash boot.sh --demo
```

From source, with the drone ([Rust](https://rustup.rs) too; about 2 GB of toolchain, then a build of some
minutes the first time):

```sh
git clone --recurse-submodules https://github.com/timetravel0/MBOS.git && cd MBOS
bash arm64/run.sh --se-example
```

An earlier Linux profile and an x86-64 kernel experiment were removed
([ADR-0026](docs/adr/0026-arm64-only.md)); they remain at git tag `linux-final`.

## Project status

Plan, milestones and current status: **[ROADMAP](docs/ROADMAP.md)**, with CI evidence
for each claim. The table of what works is generated from [project.json](project.json), whose version and
numbers a test compares with the code, the logs and the release page.

## Learn more

| To understand | Read |
|---|---|
| The words, in systems-engineering terms | [Glossary](docs/GLOSSARY.md) |
| Whether it is for you | [Limits](docs/LIMITS.md), [comparison](docs/COMPARISON.md), [scoreboard](docs/SCOREBOARD.md) |
| What went wrong | [Failure log](docs/FAILURES.md) |
| How to add a program of yours | [Programs beside the system](docs/PROGRAMS.md) |
| What real hardware needs | [Hardware](docs/HARDWARE.md) |
| What is tested and how to repeat it | [Testing](docs/TESTING.md) |
| Principles | [Manifesto](docs/MANIFESTO.md) |
| How it is built | [Architecture](docs/ARCHITECTURE.md), [Metamodel](docs/METAMODEL.md), [decisions (ADRs)](docs/adr/) |
| How it is secured | [Security](docs/SECURITY.md), [Threat model](docs/THREAT_MODEL.md) |
| How it is judged | [ASOT Challenge Suite](docs/ASOT_CHALLENGE_SUITE.md), [Requirements](docs/REQUIREMENTS.md), [Use cases](docs/USE_CASES.md) |
| Related work | [Prior art](docs/PRIOR_ART.md) |
| Every command | [Usage and test manual](docs/USAGE.md) |
| Releases | [Release notes](docs/RELEASE_NOTES.md), [how one is made](docs/RELEASING.md) |
| Contributing | [CONTRIBUTING](CONTRIBUTING.md), [CHANGELOG](CHANGELOG.md) |

## License

[Apache License 2.0](LICENSE). Details: [Licensing](docs/LICENSING.md).

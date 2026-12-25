# Limits

Read this before deciding whether MBOS is of use to you. It is a research prototype. Do not put
real, confidential or export-controlled data in it.

## Solid, research, absent

| | What | Why it is here |
|---|---|---|
| **Solid for a prototype**: tested at each change of the code, power cuts included | revisions and history; live and pinned links; impact; baselines, their comparison and restore; approval of a whole document; recovery after a power cut | automatic tests on the engine, in the guest and on the desktop: [testing](TESTING.md) |
| **Research**: works in tests, not reviewed by anyone outside | encryption of the documents; separation between persons; agents that propose; export and import | the reviews were made by agents of the kind that wrote the code |
| **Absent** | what is listed below | |

## What it cannot do

- **It computes nothing.** No formulas, units or checks of a value against a requirement. "Can
  affect" means *is linked to*, not *is wrong now*.
- **Figures in prose are not linked.** Only fields are. A number written in a text stays as it was when the field
  changes, also in the example ([scoreboard](SCOREBOARD.md)).
- **Followers are not told.** When a value changes, the documents that link to it keep their text;
  they are not marked for review. Only the person making the change sees the question.
- **The question is asked in Documents only.** Text saved from the Editor is saved without it
  ([issue 29](https://github.com/timetravel0/MBOS/issues/29)).
- **Approval does not travel through links.** A document that requires approval can have a live link
  to one that does not. Pin what must not move.
- **Approval is one other person** who may edit the document. No roles; an administrator could make
  a second account and approve with it.
- **One document at a time** in a proposal. No change order, effectivity, variants or branches.
- **One person at a time**, on one virtual machine. No network service, no simultaneous editing.
- **No exchange** with CAD, PLM, requirements or office tools.
- **The interface is in English, the built-in guide and the kitchen demonstration in Italian.** The
  example of the quickstart is in English; its collection is labelled "Guida".

## Sizes

| | At most |
|---|---|
| All documents with their history | 64 MB; history is never deleted, so the store fills |
| A document or file | 1 MB |
| Fields and links of a document | 32, each value up to 1,024 bytes |
| Documents named by an impact list | 256; beyond, it says so and names none |
| Baselines | 64 for each person |
| Persons offered when sharing | the first 4 others |
| A bundle for another installation | 8 MB |

## Platform

- **ARM64 only**, and by decision ([ADR-0026](adr/0026-arm64-only.md)). It runs as a virtual machine in
  QEMU, which emulates ARM64 on an x86 computer. Never tried on real hardware: [what is missing](HARDWARE.md). The tests run on x86-64
  Linux, the quickstart on ARM64 Linux too; macOS and hardware acceleration are not tried by this project
  ([issue 26](https://github.com/timetravel0/MBOS/issues/26)).
- The kernel, drivers and desktop are [vibeOS](https://github.com/DimitriFourny/vibeOS), a
  demonstration by another author, with patches.

## Security

- **Not a security product.** Cryptography not audited. Whoever has the disk and one password can
  read everyone's documents. Files in Home are not encrypted. Programs have no sandbox. The desktop
  itself is trusted to say who is logged in. The whole list: [threat model](THREAT_MODEL.md).
- The hash chain finds a change in the middle of the journal. It does not find that the end was cut
  or that the whole was replaced by an older copy.

## The release

- `v0.5.0-research.1` is a **prerelease without a signature**: its checksums say that the download is
  intact, not who published it. The next release is to be signed ([releasing](RELEASING.md)).
- The published files have been rebuilt with the same bytes on two x86-64 Linux machines, never on
  another architecture ([issue 25](https://github.com/timetravel0/MBOS/issues/25)).
- Kernel, programs and images of a release are built twice and compared; that says they come from the source,
  not that the source is right.
- There is no promise that documents made today open in a later version, though so far they do.

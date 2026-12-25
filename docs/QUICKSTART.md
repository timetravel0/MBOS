# Quickstart: change a parameter, see what depends on it

You will change the capacity of a drone's battery and see, before anything is saved, which
documents follow the change and which keep the revision that was agreed. The example is
synthetic: one requirement, one parameter, four documents.

## Start

Needs git, curl, Python 3 and [QEMU](https://www.qemu.org/download/) 8 or later
(macOS: `brew install qemu`; Debian, Ubuntu: `sudo apt install qemu-system-arm qemu-system-gui`).
Nothing is compiled.

```sh
git clone --depth 1 https://github.com/timetravel0/MBOS.git && cd MBOS
bash quickstart.sh
```

`bash quickstart.sh --verify` says first how far your computer is supported and what is missing, and
downloads nothing:

<!-- generated from project.json: python3 arm64/facts.py --write (hosts) -->
| Your computer | Tier | Why |
| --- | --- | --- |
| Linux on x86-64 | **fully supported** | every test of the project runs on it |
| Linux on ARM64 | **best effort** | the quickstart is tested on it at each change; building and the other tests are not |
| macOS on Apple Silicon | **best effort** | never tried by this project; issue 26 asks for it |
| macOS on Intel | **best effort** | never tried by this project |
| Linux inside Windows (WSL 2) | **best effort** | never tried by this project; the window needs WSLg |
| Windows without WSL | **unsupported** | the scripts need a Unix shell; use WSL 2 |
<!-- end -->

The quickstart downloads the published release (18 MB), checks it, puts the example in it and opens a
desktop in a window. If something is missing it says what, and how to get it.

## Six steps

1. Click the launcher (bottom left), then **Documents**.
2. **Create the first account**: any name, any password of 8 characters or more. The **recovery
   key** is shown once; for this example you may just press **I have written it down**. With
   documents you care about, write it down: without it and without a password they are lost.
3. **Battery capacity** is selected. Under **Details**, look at `capacity_wh = "190"`, then scroll:
   *Used by* and *Affects* name the documents with a live link to it, *Pinned (not affected)* the
   one that keeps a revision.
4. Make a baseline: press **Ctrl+H**, type `PDR`, press Enter. It keeps the exact revision of all
   six documents. Close the window of **Baselines**.
5. Click the row `capacity_wh = "190"`, write `170` in the box below on the right, press **Set**.
   Nothing is saved yet: a question names what follows.

   ![The question before saving: the change can affect Power budget and Endurance test plan
   directly, and System design description in two steps](assets/quickstart-impact.png)

   Press **Set** in the question. Battery capacity is now at revision 3.
6. Press **Ctrl+H** again, choose **What differs now** under **Show**. One document changed,
   `190` to `170`; two did not change but follow a link that moved. *Battery ICD, issue A* is not
   in the list: it is pinned to revision 2, the one agreed with the supplier.

   ![The baseline PDR compared with now](assets/quickstart-baseline.png)

That is the idea: the number is in one place, the others link to it, and a link says whether it
follows or keeps.

**What MBOS did not do.** It did not check 170 Wh against the requirement (187.5 Wh would be
needed), did not rewrite any text and did not mark the followers for review. It says who
depends on the value; the engineering stays with you. More in [Limits](LIMITS.md).

## Go deeper

**Put it back.** In Baselines, with *Battery capacity* chosen, press **Restore this document…** and
confirm. It becomes revision 4, equal to revision 2; revision 3 stays in the history.

**See the whole thread.** Close Baselines and press **Ctrl+G**: the requirement on the left, the
followers on the right, the pinned link dotted.

**Approval.** A document you own can require another person's approval:

1. Open **People** from the launcher and add a second person. Close Documents and open it again.
2. Create a document: write its name at the bottom left, press Enter, close the Editor.
3. Press **Ctrl+U** and let the person edit it (**Can edit**). Press **Ctrl+P**, then
   **Require approval**.

From now on every change to it, yours too, waits in **Approvals** until another person who may edit
it has read it whole. Opened with nothing waiting, **Approvals** says who proposed and who approved what, and when. The documents of the example belong to the system, not to you, so they
cannot be shared or made to require approval. If a document that requires approval has a live
link to one that does not, changing the second needs no approval: pin what must not move.

Everything else is in the [usage manual](USAGE.md); the words in the [glossary](GLOSSARY.md); how
this relates to PLM, SysML and requirements tools in the [comparison](COMPARISON.md).

## Again, or from source

| Command | What it does |
|---|---|
| `bash quickstart.sh --help` | the steps, in the order of the work |
| `bash quickstart.sh --verify` | says how far this computer is supported and whether it has what is needed |
| `bash quickstart.sh --fresh` | starts the example again from nothing |
| `bash quickstart.sh --from-source` | builds this checkout (Rust, about 2 GB of toolchain, some minutes) |

A build from source is newer than the published release. There the question also names the
pinned documents, with the revision they keep, and those that require approval; and Documents
knows a new person without being opened again.

To leave, close the QEMU window. Your changes are kept in `arm64/.quickstart/data.img`.
`python3 arm64/walkthrough.py` does these steps by itself and times them.

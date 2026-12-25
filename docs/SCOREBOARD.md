# Scoreboard: one change, three ways, losses included

One task of systems engineering, done with MBOS and with a folder of office files, and set beside what a
PLM and a requirements tool document. The numbers of the first two are measured; the third was
**not run**: those tools need a licence, and what is said of them is what their makers write, linked. It
extends the [comparison](COMPARISON.md) and must agree with it.

**In one sentence:** on six documents MBOS finds what a search misses and tells what was agreed
from what must change; it is slower to answer, stops naming at 256 documents, and does nothing that established
tools do not already do, most of it more completely.

## The task

The drone of the [quickstart](QUICKSTART.md): a battery capacity constrained by a requirement goes from 190
to 170 Wh.

1. Which documents are affected?
2. What does the baseline *PDR* hold, and what differs now?
3. Who approved what, and when? (In MBOS on a note that requires approval, because the documents of the
   example belong to the system and cannot require it.)

## Measured: a folder of copies and MBOS

<!-- generated from arm64/challenge/scoreboard.json: python3 arm64/facts.py --write (scoreboard) -->
| Question | Measure | Folder of copies | MBOS | Better |
| --- | --- | --- | --- | --- |
| What is affected? | documents that follow, found | 2 of 3 | 3 of 3 | MBOS |
|  | agreed value mixed with those to change | 1 | 0 | MBOS |
|  | time to the answer, everything open | 0.001 s, a program | 4.0 s, 7 actions on the desktop | copies |
|  | time to the answer, from nothing | no start needed | 16.3 s: start, account, baseline, change | copies |
|  | 1,000 followers among 10,000 documents | all named, in 0.7 s | none named: a list ends at 256, and says so (by its code and tests, not in this run) | copies |
| What can drift? | copies of the figure that should follow it | 3 | 1, in the prose of the parameter itself | MBOS |
|  | files to open and correct after the change | 3 | 1 | MBOS |
| What does the baseline hold? | changed since | 3 files differ, in 0.0003 s | 1 changed, 2 whose link moved; 2.5 s, 5 actions | copies on time, MBOS on the reason |
| Who approved what, when? | found in what is kept | 0: nothing records it unless somebody keeps a register | proposer, approver, day and hour, without the year; 5.2 s, 4 actions | MBOS |
<!-- end -->

**How the folder is made.** By a script, with one mechanical rule: wherever the example has a link, the
file holds a copy of the figures of the document it links to. Parameters and budgets are `.xlsx`, the rest
`.docx`; the baseline is a copy of the folder; the search opens every file and looks for the number 190.

**What the search misses and mixes.** *System design description* follows the capacity through the power
budget: it holds the 300 W of the budget and not the 190, so no search for 190 finds it. The interface document
agreed with the supplier holds 190 on purpose, and looks like the ones to correct.

**What the numbers are not.** Nobody was timed. The seconds of the folder are a program reading files; those
of MBOS are a script working the mouse and keyboard of an emulated desktop, with its pauses. An action is
a click, a key combination or a text typed. One run on one machine (x86-64 Linux, 2 processors); expect
other seconds elsewhere, and the same counts. What MBOS finds (3 of 3, 1 changed, 2 moved) is not counted here: the
walkthrough stops if the system says anything else. That the folder records no approval is so by construction. The example is this project's own: six documents, one change.

**What would help the folder.** Workbooks that link to each other, fields in documents, one source and a
build: each removes copies. The last is measured on another example by `arm64/challenge/compare.py`
([testing](TESTING.md)), and comes close to MBOS. A register of approvals, if somebody keeps it, answers question 3.

## Documented: PLM and requirements tools

Read in December 2026; not installed, not timed.

| Question | What the makers document | Beside it, MBOS |
|---|---|---|
| What is affected? | Windchill: from a change request one [collects upstream or downstream linked objects](https://support.ptc.com/help/windchill/r13.1.2.0/en/Windchill_Help_Center/reqmgmt/RMChangeImpact.html) into its table of affected objects, remote requirements included. DOORS Next: a link whose end changed is [suspect](https://www.ibm.com/docs/SSYMRC_7.0.3/com.ibm.jazz.vvc.doc/topics/c_linkval.html) until a person looks | **behind**: no change request over several documents, no suspect links, nothing outside MBOS. The question comes by itself before saving |
| What does the baseline hold? | Windchill: a [baseline](https://support.ptc.com/help/windchill/r13.0.2.0/en/Windchill_Help_Center/baselines/BaselineAbout.html) is a fixed list with one version of each object, which can be locked; two can be compared | **equal** in kind; behind in that one cannot choose the members. A baseline in MBOS cannot be edited by anyone |
| Who approved what, when? | Windchill: a [history of promotions and votes](https://support.ptc.com/help/wnc/r12.0.0.0/en/Windchill_Help_Center/ObjectOviewInfoTablesHistory.html), and [electronic signatures](https://support.ptc.com/help/windchill/wc110_hc/whc_en/Windchill_Help_Center/NewandChanged_QMSElectronicSignatures.html) on reviews and change objects | **behind**: one approver, no roles, no signature, no approval of a baseline |

## Where MBOS loses, whatever the example

| | |
|---|---|
| Scale | 64 MB for everything; impact lists of 256; tested with 10,000 synthetic objects, never with a project |
| Integrations | none |
| Standards | none implemented |
| Several persons | one at a time, on one virtual machine |
| Maturity | a research prerelease in an emulator, reviewed by no one outside |
| Figures in prose | MBOS links fields. "Rounded up to 190" in the text of the parameter stayed 190 after the change |

All with their sources in [Limits](LIMITS.md).

## Do it again

```sh
python3 arm64/walkthrough.py --approval
python3 arm64/challenge/scoreboard.py
```

The first needs what the quickstart needs and works on the published release. Raw numbers of the run shown
here: [scoreboard.json](../arm64/challenge/scoreboard.json).

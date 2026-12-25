# MBOS beside PLM, SysML and requirements tools

For someone deciding whether MBOS is worth an hour. Short answer: **it replaces none of the tools
you use.** It is a research prototype of one idea, that links, impact, baselines and approval
belong to the operating system, under every application, and not to one application.

What is said of other products comes from their public documentation, linked below and read in
December 2026. None of them was installed or measured against MBOS. What is said of MBOS can be tried with the
[quickstart](QUICKSTART.md) or is tested ([testing](TESTING.md)).

## What established tools already do

None of MBOS's mechanisms is new, and several are more complete elsewhere:

- **PLM (Teamcenter, Windchill class).** Siemens describes
  [change management with impact analysis](https://blogs.sw.siemens.com/wp-content/uploads/sites/14/2023/11/Siemens-SW-Teamcenter-Change-Management-Fact-Sheet.pdf)
  over parts, assemblies, documents and products. PTC documents
  [baselines whose members a change notice updates](https://support.ptc.com/help/wnc/r11.1.2.0/en/Windchill_Help_Center/NewandChanged_ChangeManagement_Impact_Association.html)
  and [change with effectivity ranges](https://support.ptc.com/help/windchill/r13.0.2.0/en/Windchill_Help_Center/WADM/WADMConfigLevelChgMgmt.html).
- **Requirements tools (DOORS Next class).** IBM documents streams, change sets and baselines, and
  [link validity](https://www.ibm.com/docs/SSYMRC_7.0.3/com.ibm.jazz.vvc.doc/topics/c_linkval.html):
  when either end of a link changes, the link becomes suspect until a person looks at it. MBOS has
  nothing like it.
- **SysML tools.** SysML v2 is an [adopted OMG standard](https://www.omg.org/news/releases/pr2025/07-21-25.htm)
  with formal semantics and a [standard API](https://www.omg.org/spec/SystemsModelingAPI). MBOS has
  neither: its links are named by the user and mean nothing to it.
- **Git.** Immutable, hash-chained history, branches and merge, on any computer.

## Where MBOS is different

| | Usual practice | MBOS |
|---|---|---|
| Where links live | in one tool; what is outside it, a text file, a letter, is attached or copied | in the store below the applications: Documents, the Editor, Thread and Baselines open the same objects, through one service that checks each request |
| Live or pinned | often a setting of the view or of the configuration | written in each link, by its author, and visible to whoever changes the target and may read the document |
| Impact | a report one asks for | also a question before the change is saved (in Documents) |
| History | kept by the application's database; its administrators can usually change the database | an append-only file, each record chained to the one before by its hash, all of it checked each time it is opened. Limits: [glossary](GLOSSARY.md#words-of-the-project) |
| Programs that act alone | accounts with the rights of a user | an agent may only propose, on the documents it was given |

The same task done three ways, with numbers: [scoreboard](SCOREBOARD.md).

The column "usual practice" is this project's reading, not a survey. Whether the difference is worth
anything is the research question; what is measured so far is with ordinary files
([scoreboard](SCOREBOARD.md), `arm64/challenge/compare.py`), not with these tools.

## Where MBOS is behind

| | MBOS today |
|---|---|
| Scale | one journal of 64 MB that only grows; documents of 1 MB; impact lists of 256. Tested with 10,000 synthetic objects on the engine, never with a real project |
| Users | accounts on one virtual machine, one person at a time. No server, no network, no simultaneous work |
| Integrations | none: no CAD, no ALM, no office formats, no API from outside. In: text and files as they are. Out: text, files, bundles for another MBOS |
| Standards | none implemented: no ReqIF, STEP, OSLC, SysML or KerML; no claim about EIA-649, ISO 10007 or ISO/IEC/IEEE 15288 |
| Change process | one document per proposal, one approver, no roles, no change order over several documents, no effectivity, no variants, no branches |
| Analysis | no units, no formulas, no check of a value against a requirement, no verification matrix, no suspect links |
| Assurance | not audited, not certified, no support; reviewed by agents of the kind that wrote it, not by an outside person |
| Maturity | a research prerelease in an emulator; the format of the journal may change |

## When to use what

- You manage a product: use a PLM. You write and verify requirements: use a requirements tool. You
  model a system: use a SysML tool. MBOS is not trying to be any of them.
- You want to see how it feels when *every* document has links, impact and baselines: try the
  [quickstart](QUICKSTART.md), and tell us where it breaks in
  [an issue](https://github.com/timetravel0/MBOS/issues).

# Glossary: MBOS words in systems-engineering terms

For readers who know configuration management. Where MBOS means less, or something else, than
the usual term, the last column says so.

| Usual term | In MBOS | Where it differs |
|---|---|---|
| Configuration item (CI) | a **document** (also *model object*): text or a file, with typed fields, links, an owner and a history. Its identity is a number that never changes, whatever its name | every document is under revision control from its creation; there is no act of selecting CIs, and no product structure |
| Part number, document number | the object's identity (*Object 1*) | assigned by the system, not by your numbering scheme; put yours in a field, as `req_id` in the example |
| Parameter, attribute | a **field** of a document: text, whole number, yes/no | no units, no decimals as numbers, no formulas |
| Requirement | a document with the fields you choose | nothing is evaluated against it |
| Document type, template | a **type**: which fields its documents must have, and of which kind | no inheritance, no rules on which types a link may join |
| Revision | the same: an immutable state of one document. Every save makes one | revisions are 1, 2, 3 and are never "released": there are no life-cycle states such as *in work* or *released* |
| Trace link | a **link** from one document to another, with a name you give it (`verifies`, `constrained_by`) | the name is free text to MBOS; it does not know what *verifies* means |
| Reference to the latest / to a fixed revision | a **live** link follows the current revision; a **pinned** link keeps one | what a follower says is not rewritten when the target changes: its link leads elsewhere |
| Suspect link | nothing | a live link moves silently for its owner; compare with a baseline to find links that moved |
| Change impact | **Affects**: documents that reach this one through live links, directly or in steps. Documents asks before saving | potential impact by dependency, not an evaluation of consequences; the Editor saves text without asking |
| Traceability, digital thread | **Thread** (Ctrl+G): what a document rests on, what depends on it | only between documents in MBOS; nothing outside it |
| Baseline | the same word: a named, immutable list of the exact revision of every document | it covers everything you can read, not a chosen set; making one is one person's act and is not itself approved |
| Effectivity, variants, branches | nothing | |
| Change request, change order | a **proposal**: a change of one document waiting for a decision | one document at a time; no request that groups several |
| Approval, release | **Require approval** on a document: from then on each change is a proposal another person reads whole and approves | one approver, any other person who may edit; no roles, no boards, no electronic signature in a legal sense |
| Status accounting | **History**, **As of** a date, **Approvals** (who proposed, approved, refused) | no reports |
| Configuration audit | a baseline compared with now | no evidence attached to requirements |
| Single source of truth | the **journal**, also *authoritative source of truth* (ASOT): one append-only file from which everything shown is rebuilt | for one installation; two installations exchange bundles, they are not synchronised |

## Words of the project

- **Journal.** The file all changes are appended to. Each record carries the hash of the one before
  it, so a change in the middle is found. Cutting the end, or replacing the whole with an older copy,
  is not found without a copy of its last hash kept elsewhere.
- **ASOT Challenge Suite.** Ten scenarios written to find out whether the idea is better than files.
  Single checks run; no scenario passes as a whole. [Suite](ASOT_CHALLENGE_SUITE.md).
- **Recovery key.** Opens the documents if every password is lost. Shown once.
- **Agent.** A program that may read documents given to it and propose changes; it never approves.
  Today a script, no AI model.
- **Bundle.** A file with documents, history and links, for another installation of MBOS only.
- **vibeOS.** The kernel and desktop MBOS runs on; not written by this project.
- **modeld, principal, capability, ADR.** Words of the design documents; you do not need them to
  use MBOS.

The functions of configuration management this table follows (identification, change management,
status accounting, verification) are those of SAE EIA-649, as summarised in the
[NASA Systems Engineering Handbook, 6.5](https://www.nasa.gov/reference/6-5-configuration-management/).
MBOS claims conformance to no standard.

# Opus 5.6 autonomy prompt — MBOS maturity for systems engineering experts

Repository: `timetravel0/MBOS` (public, Rust). Work on master unless a
milestone says otherwise. This file is the complete brief: execute it
end to end, milestone by milestone, with the fewest possible stops.
Predictable decisions are pre-answered below; anything not covered is
decided by the endpoint and the ground-truth judgement, and declared
in the final report.

## Ground truth (owner, 25 Dec 2026)

Daniele, the owner, judged MBOS on 25 Dec 2026:

> "Secondo me MBOS non è ancora maturo, documentato e semplice
> nell'utilizzo a sufficienza per essere apprezzato da esperti di
> system engineering."
> (MBOS is not yet mature, documented and simple enough to use to be
> appreciated by systems engineering experts.)

Consequence already decided: **no promotion until the maturity gate
in this prompt passes** — no Show HN, no social carousel/reel, no
launch posts. The launch pack already in the repo
(`docs/launch-show-hn.md` and related drafts) stays parked, untouched,
until Daniele re-opens promotion after this work. A build-in-public
carousel draft exists outside the repo and is likewise held.

## Endpoint

An experienced systems engineer who has never seen MBOS can, within
minutes and without reading theory first:

1. understand what MBOS is for, in systems-engineering vocabulary;
2. run one real example end to end and see the value with their own
   hands (change a value, see downstream impact, see what a baseline
   pins);
3. judge honestly what is prototype, what is solid, and where MBOS is
   behind established PLM/MBSE tools.

MBOS stays an honest research prototype. The goal is not to look
finished; it is to be *judgeable* — every claim in the docs is one
the code keeps, every limit is declared before an expert finds it.

## Current state (verify before acting; repo wins over this file)

- Master at prompt-writing time: `52c0be6`. Launch pack merged
  (`3fc42ca`): hero README with a real QEMU capture, one-paste try-it,
  community/Show HN drafts, issues #25–#29 open.
- Prerelease `v0.5.0-research.1` published **unsigned** by owner
  decision; signing declared from the next release. Checksums match.
- Model: model objects in an append-only hash-chained journal (ASOT);
  documents reference live or pinned values instead of copying them;
  change impact is queryable; baselines, whole-object approvals,
  agents-propose/persons-decide, encrypted journal, Challenge Suite
  oracles.
- **ARM64 only** (ADR-0026). Do not widen platform scope.
- If any fact above has moved, trust the repo, note the divergence in
  the report, and adapt the milestone — do not stop to ask.

## Milestones

### M0 — Audit as an external SE reader

Read README and docs as a systems engineer landing cold, then do a
fresh-clone walkthrough exactly as documented, no insider shortcuts.

- Measure time-to-first-success: minutes from clone (or one-paste
  demo) to the first moment the reader sees a value change propagate
  or an impact report. Record the number.
- Keep a friction log: every point where the reader must guess, read
  theory before acting, hit an unexplained term (ASOT, journal,
  pinned/live…), an error that does not explain itself, or a README
  promise the code does not keep.
- Deliverable: `docs/maturity-audit-se.md` with measured timings,
  friction log ranked by severity, and the fix list mapped to
  M1–M5. This audit is the baseline every later milestone is
  measured against.

Gate: audit committed, timings are measured, not estimated.

### M1 — Five-minute quickstart, real SE example

One command path from zero to the core gesture, using a recognisable
systems-engineering example — not a toy: a requirement, a parameter
it constrains, a document that references the parameter, a baseline
that pins an approved revision.

- The reader changes the parameter and MBOS names the downstream
  impact (documents that follow, documents pinned, approvals
  affected) before anything is saved.
- Target: first success in **≤ 5 minutes** from a fresh clone or the
  one-paste demo, measured by re-running the M0 walkthrough script.
- Every error on this path explains what happened and what to do
  next, in plain language. No stack traces as user interface.
- The quickstart lives at the top of the README and as
  `docs/QUICKSTART.md`; theory links come after the gesture, never
  before it.

Gate: scripted fresh-clone walkthrough passes within the time
budget; the example runs from the documented commands verbatim.

### M2 — Documentation for expert users

Rewrite/extend docs for a reader who already knows systems
engineering and is evaluating MBOS against what they use today.

- **Vocabulary mapping**: MBOS concepts mapped explicitly to SE terms
  — configuration item, baseline, change impact, traceability,
  approval, revision — in a glossary (`docs/GLOSSARY.md`) and inline
  at first use. Where MBOS deliberately differs from the standard
  meaning, say so in one sentence.
- **Honest comparison**: a page comparing MBOS with established
  PLM/MBSE practice (e.g. Teamcenter/Windchill-class PLM, SysML
  tooling, requirements tools): where MBOS is different (documents
  reference live/pinned values, impact is queryable, journal is
  append-only and hash-chained), where it is behind (scale,
  integrations, standards coverage, multi-user, maturity), and what
  it is not trying to replace. No marketing superlatives; an expert
  must be able to trust this page.
- **Limits declared**: known limitations, prototype boundaries,
  ARM64-only, unsigned prerelease status, what breaks or is absent.
  Limits sit where a reader evaluating adoption will see them, not
  buried.
- **No unkept promises**: every README/docs claim checked against
  the code; fix the claim or fix the code, and log which.

Gate: glossary + comparison + limits pages committed; claim-check log
in the audit file shows zero unkept promises on the front-door path.

### M3 — Usability hardening

- CLI help: every command `--help` states purpose, example, and
  output meaning; top-level help reads as a map of the workflow
  (create → reference → baseline → change → impact → approve).
- Examples reproducible: every documented example is executed by a
  test or script in CI/local checks, so docs cannot silently rot.
- Naming: commands and flags use SE-recognisable words where the
  concept matches; internal names (ASOT etc.) explained, not leaked
  as required vocabulary.
- Error messages audited on the main paths: cause + remedy, no
  internal jargon without a gloss.

Gate: help/example tests pass; a new reader can discover the M1
workflow from `--help` alone.

### M4 — Maturity signals

- **Signed release path**: prepare everything up to the signing key —
  release workflow, checksum/signing steps documented, verification
  instructions for users. The signing key is Daniele's: **never sign
  or publish a release without him**. Stop at the exact step that
  needs his key and declare it as a residual with the command he
  runs.
- Changelog maintained (`CHANGELOG.md`), versioning policy stated
  (what `research` prereleases mean, what would make a 1.0).
- Test evidence visible: how to run the suite, what it covers
  (Challenge Suite oracles included), current pass state stated
  honestly with the date it was measured.
- Issues #25–#29 triaged against this maturity work: link, close
  with evidence, or leave with a stated reason. Do not close on
  intention.

Gate: release path ready-to-sign, changelog/versioning committed,
test evidence reproducible from docs.

### M5 — External-reader validation

- Scripted fresh-clone walkthrough (clean environment, documented
  commands only) covering quickstart + one docs deep-dive path;
  timings recorded against the M0 baseline.
- Docs tested against code: automated check that documented commands
  and outputs still match; failures fixed in docs or code.
- Re-run the M0 friction log: every item closed with evidence or
  carried as a declared residual with severity.

Gate (the maturity gate): time-to-first-success ≤ 5 minutes,
friction log closed or residual-declared, zero unkept front-door
claims, comparison/limits/glossary live. Only when this gate passes
may promotion be *proposed* to Daniele — publishing anything remains
his decision.

## Rules

- **ARM64 only.** No platform widening, no x86 promises.
- **No promotion**: no Show HN, no social posts, no launch activity,
  no editing the parked launch drafts to "improve" them. Maturity
  first.
- **Never invent claims.** Numbers, timings and comparisons are
  measured or attributed; if it cannot be verified, it does not go
  in the docs.
- **Honest prototype framing** everywhere: what is solid, what is
  research, what is absent.
- Signing/publishing releases, spending, and anything irreversible
  stops at Daniele. Everything else: decide and declare.
- Public repo: clean commit messages, tests run before push, batch
  per milestone (one coherent commit or PR per milestone, not a
  drip). Verify master has not moved under you before pushing;
  other agents also merge here.
- Keep prior versions recoverable; do not rewrite history.

## Report format

Final report in **Italian**, per milestone M0–M5: what shipped
(commit links), measured evidence (timings before/after, test
results), gate status, residuals declared (including the exact
signing step waiting on Daniele), and a one-line verdict on whether
the maturity gate passed. If a milestone could not be completed,
say what blocked it and what remains — never report intention as
result.

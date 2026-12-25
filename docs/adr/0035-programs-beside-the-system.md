# ADR-0035: Programs beside the system

Status: accepted (arm64-native). Builds on ADR-0033. Work order: maturity amendment, M8.

## Decision

1. **Only agents.** A program from outside the core gets an agent's channel (ADR-0033) and nothing else of
   MBOS. There is no second kind of access and no new request to the service.
2. **A written contract with a number.** [PROGRAMS](../PROGRAMS.md) is what a program may rely on;
   `mbos_client::PROGRAM_CONTRACT` is its version, and a program does not build against another one.
3. **Outside, pinned.** Programs live outside `arm64/`, each named in `programs/programs.lock` by repository and
   full commit. `arm64/programs.sh` takes the files of that commit and accepts one package with one
   program, both of that name and of no name in the tree: all programs are built into one directory, so a
   second one called `modeld` would take the place of the service. Every new crate `cargo` sees must be one of
   the locked ones, at its place in the tree; build scripts and macro crates are refused.
4. **Only if asked.** `MBOS_PROGRAMS=1` when the tree is staged. Releases are built without.
5. **The person chooses.** The image lists its programs in a read-only file; Agent grants offers them beside
   the scripted agent of the core, and starts the chosen one with the channel of the grant.
6. **Needs, not features.** What a program could not do goes in the ROADMAP under its name.

## Consequences

- Who builds the image decides what is in it. A program built in runs, once started, with the freedom of any
  program of the session: files in `/data/home` and the network. The grant limits documents only.
- The pin says which code enters; reading it before the pin moves is the protection against what the code does.
- Reviewed independently before the merge. Found and fixed: a second program named like one of the core was
  accepted and would have replaced it; crates from outside the tree were accepted by path; a variable left in the
  environment would have put programs in a release.
- A grant does not say which program it was given for: **Start again** starts the one chosen in the list.
- Adding a program needs a build. Installing one in a running system is not part of this.

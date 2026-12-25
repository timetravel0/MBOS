# ADR-0035: Programs beside the system

Status: accepted (arm64-native). Builds on ADR-0033. Work order: maturity amendment, M8.

## Decision

1. **Only agents.** A program from outside the core gets an agent's channel (ADR-0033) and nothing else of
   MBOS. There is no second kind of access and no new request to the service.
2. **A written contract with a number.** [PROGRAMS](../PROGRAMS.md) is what a program may rely on;
   `mbos_client::PROGRAM_CONTRACT` is its version, and a program does not build against another one.
3. **Outside, pinned.** Programs live outside `arm64/`, each named in `programs/programs.lock` by repository and
   full commit. `arm64/programs.sh` takes the files of that commit, refuses a name the core has, and
   resolves without the network, so no other crate comes in.
4. **Only if asked.** `MBOS_PROGRAMS=1` when the tree is staged. Releases are built without.
5. **The person chooses.** The image lists its programs in a read-only file; Agent grants offers them beside
   the scripted agent of the core, and starts the chosen one with the channel of the grant.
6. **Needs, not features.** What a program could not do goes in the ROADMAP under its name.

## Consequences

- Who builds the image decides what is in it. A program built in runs, once started, with the freedom of any
  program of the session: files in `/data/home` and the network. The grant limits documents only.
- A build script or a procedural macro of such a program would run on the machine that builds. The pin says which
  code that is; reading it before the pin moves is the protection, and there is no other.
- A grant does not say which program it was given for: **Start again** starts the one chosen in the list.
- Adding a program needs a build. Installing one in a running system is not part of this.

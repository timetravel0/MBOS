# MBOS — Model-Based Operating System

**One source of truth for your data, your documents and the system that runs them.**

MBOS is a research operating environment. Its question: what if the operating system itself
knew *what your information means and how it is connected*, instead of only storing files?

## The problem

The same fact lives in many places. A budget figure sits in a spreadsheet, is copied into a
report, a contract and a configuration file, and a service runs with it. When it changes:

- copies drift apart, and nobody knows which one is right;
- nobody can tell what else depends on it before changing it;
- history and approvals live in different tools, if anywhere;
- permissions are defined again in every place the value appears.

## The idea

In MBOS every piece of information is a **model object** with an identity, an owner and a
history, stored in one **append-only journal**: the authoritative source of truth (ASOT).

- **Documents reference values instead of copying them.** A report says "Budget
  `{{budget:value}}`" and always shows the current value. A contract can instead *pin* the
  value approved at a given revision.
- **Every change is traceable.** Who changed what, when, and with what authority. The journal is
  hash-chained, so tampering is detectable, and any past state can be rebuilt.
- **Impact before change.** Ask "what depends on this?" and get a preview before committing.
- **The model governs the running system, not just documents.** Services, their configuration and
  their permissions are model objects too. A local broker enforces the policy on real Linux
  processes and records what was *desired* separately from what was *observed*.
- **AI is a proposer, not an authority.** Agents can read what they are granted and propose
  changes; a person approves them.

```text
budget = 50 000  ──► report   "Budget 50 000"   (live reference)
                 └─► contract "Budget 50 000"   (pinned to revision 1)

budget = 60 000  ──► report   "Budget 60 000"   updated automatically
                 └─► contract "Budget 50 000"   unchanged, as approved
impact(budget)   =   [report]
```

## Try it in two minutes

Requires [Rust](https://rustup.rs). On macOS or Linux:

```sh
git clone https://github.com/timetravel0/MBOS.git && cd MBOS
cargo run -- /tmp/mbos-demo.db serve 127.0.0.1:8080
```

Open http://127.0.0.1:8080 and paste the token printed after `MBOS WEB READY`. With **+ Data** create
`budget`, then with **+ Document** a document that references it; change the budget and watch the
document follow. Explore history, baselines and impact.

This is the local development workspace: single user, no security boundary. The secure profile
(a bootable Linux VM with the policy broker) and every other feature are covered step by step,
with expected outputs, in the **[usage and test manual](docs/USAGE.md)**.

## What MBOS is not (yet)

- Not production software and not a security product: a research prototype.
- Not its own kernel: it runs on Linux today. An independent kernel is a later research track.
- Not a claim that its individual mechanisms are new. The hypothesis is that integrating them
  into one operating environment gives measurable benefits, and the project plans to test this
  against a properly configured Linux setup (systemd, permissions, scripts).

## Project status

Plan, milestones and current status: **[ROADMAP](docs/ROADMAP.md)**, the only place where status
is stated, with CI evidence for each claim.

## Learn more

| To understand | Read |
|---|---|
| Principles | [Manifesto](docs/MANIFESTO.md) |
| How it is built | [Architecture](docs/ARCHITECTURE.md), [Metamodel](docs/METAMODEL.md), [decisions (ADRs)](docs/adr/) |
| How it is secured | [Security](docs/SECURITY.md), [Threat model](docs/THREAT_MODEL.md) |
| How it is judged | [ASOT Challenge Suite](docs/ASOT_CHALLENGE_SUITE.md), [comparison with systemd](docs/COMPARISON.md), [Requirements](docs/REQUIREMENTS.md), [Use cases](docs/USE_CASES.md) |
| AI integration | [AI integration](docs/AI_INTEGRATION.md) |
| Related work | [Prior art](docs/PRIOR_ART.md) |
| Every command | [Usage and test manual](docs/USAGE.md) |
| Contributing | [CONTRIBUTING](CONTRIBUTING.md), [CHANGELOG](CHANGELOG.md) |

## License

[Apache License 2.0](LICENSE). Details: [Licensing](docs/LICENSING.md).

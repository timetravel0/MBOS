# MBOS — Model-Based Operating System

**Everything is a model. Everything is connected. Every governed change is traceable.**

MBOS is a research project exploring an operating environment built on Model-Based Systems Engineering (MBSE) and Authoritative Source of Truth (ASOT). Its goal is to make information, dependencies, policies and executable behavior first-class system resources.

## Status
Architecture baseline v0.0.1; no working OS yet. Host-first Rust prototype, followed by independent kernel research.

## First demonstration
Create a structured fact, reference it from two documents, freeze one revision, update the fact, inspect downstream impact, restart and recover the journal.

## Documentation
- [Manifesto](docs/MANIFESTO.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Metamodel](docs/METAMODEL.md)
- [Requirements](docs/REQUIREMENTS.md)
- [Use cases](docs/USE_CASES.md)
- [Roadmap](docs/ROADMAP.md)
- [Security](docs/SECURITY.md)
- [Prior art](docs/PRIOR_ART.md)
- [Host-first decision](docs/adr/0001-host-first.md)
- [Licensing](docs/LICENSING.md)
- [Contributing](CONTRIBUTING.md)

MBOS does not claim SysML conformance or novelty of its individual mechanisms. Its research hypothesis is that integrating them into an operating environment yields measurable benefits.

## Prototype candidate
See [prototype usage and limitations](docs/PROTOTYPE.md). Run `cargo test` to verify locally. This is not a bootable operating system.

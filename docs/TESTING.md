# Testing: what is checked, and how to repeat it

The numbers of the last run, with its date and its commit, are in the [ROADMAP](ROADMAP.md), the only
place where status is stated. Here is what each suite shows, what it does not, and the command.

| Suite | Shows | Does not show |
|---|---|---|
| Quickstart walkthrough, `arm64/walkthrough.py` | the steps of the [quickstart](QUICKSTART.md) work as written, on the published release or on a build, with real mouse and keyboard input; and in how many seconds | that a person understands them; the time to read |
| Documentation, `arm64/docs-test.py` | links lead somewhere, the commands in the front-door pages exist, words quoted from the screen are in the programs, every script explains itself with `--help` | that a sentence is true |
| Model, host tests | revisions, links, impact, baselines, approval, encryption, damaged and random input | anything about the screen |
| ASOT Challenge Suite, runnable checks | single oracles of the [ten scenarios](ASOT_CHALLENGE_SUITE.md), against answers written by hand | a whole scenario: none passes yet; the run prints what is missing |
| Service acceptance, `arm64/model-test.py` | the service in the guest: hostile clients, races, power cuts, damaged disks, persons, approval, agents, export and import | an attack by a person |
| Desktop end to end, `cargo xtask e2e` | the applications, driven with real input, with screenshots; then the journal is read from the disk and compared | ease of use |

Nobody outside the project has reviewed the code or been observed using it.

## The quickstart and the documentation (seconds)

Needs QEMU, Python 3, curl. From the root of a clone:

```sh
python3 arm64/docs-test.py
python3 arm64/walkthrough.py --clone https://github.com/timetravel0/MBOS.git
```

Expected: `DOCS PASS` and `WALKTHROUGH PASS: first success after … s`. Screenshots, console and
times are in `arm64/.quickstart/walkthrough`.

## Everything else (Rust, some minutes to an hour)

```sh
git submodule update --init arm64/vibeos
stage=$(bash arm64/stage.sh)
(cd "$stage" && cargo test --locked -p mbos-model --lib)
(cd "$stage" && cargo test --locked --release -p mbos-model --test random)
(cd "$stage" && cargo test --locked --release -p mbos-model --test challenge -- --nocapture --test-threads=1)
python3 arm64/challenge/compare.py "$stage"
python3 arm64/model-test.py "$stage"
(cd "$stage" && cargo xtask e2e --only mbos --release --tcg --no-net --timeout 600)
```

Expected: `test result: ok` from the first three, and one line PASS or FAIL for each oracle of the third,
where FAIL names a missing capability and does not fail the run; `MBOS MODEL ACCEPTANCE PASS` from
`model-test.py`; `0 failed` from the last. The workflow
[arm64.yml](../.github/workflows/arm64.yml) runs all of it at each change of `arm64/`,
and keeps screenshots and logs.

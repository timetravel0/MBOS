# Testing: what is checked, and how to repeat it

What each suite shows, what it does not, and the command. The run and the commit behind the numbers are in the
[ROADMAP](ROADMAP.md).

<!-- generated from project.json: python3 arm64/facts.py --write (tests) -->
Measured on 2026-12-25, all passing except where said; each run of the workflow compares them again.

| Suite | Result |
| --- | --- |
| Model, host tests | 153 |
| Model, random histories | 5 |
| ASOT Challenge Suite | 9 single oracles pass, 14 capabilities are missing and say so; no scenario passes as a whole |
| Service acceptance | 223 checks |
| Desktop end to end | 718 checks, 301 of them on MBOS's applications |
| Kitchen thread, desktop | 31 checks |
<!-- end -->

| Suite | Shows | Does not show |
|---|---|---|
| Quickstart walkthrough, `arm64/walkthrough.py` | the steps of the [quickstart](QUICKSTART.md) work as written, on the published release or on a build, with real mouse and keyboard input; and in how many seconds | that a person understands them; the time to read |
| Documentation, `arm64/docs-test.py` | links lead somewhere, the commands in the front-door pages exist, words quoted from the screen are in the programs, every script explains itself with `--help` | that a sentence is true |
| Facts, `arm64/facts.py` | version, numbers, tiers of support and the status table are the same in [project.json](../project.json), in the documents, in the scripts, in the test logs and on the release page | that a limit was not forgotten |
| Demo, `arm64/demo.py` | a build can be started, typed in, clicked, and shows the result of the quickstart; otherwise no demo is made | what the walkthrough does not touch |
| Model, host tests | revisions, links, impact, baselines, approval, encryption, damaged and random input | anything about the screen |
| ASOT Challenge Suite, runnable checks | single oracles of the [ten scenarios](ASOT_CHALLENGE_SUITE.md), against answers written by hand | a whole scenario: none passes yet; the run prints what is missing |
| Service acceptance, `arm64/model-test.py` | the service in the guest: hostile clients, races, power cuts, damaged disks, persons, approval, agents, export and import | an attack by a person |
| Desktop end to end, `cargo xtask e2e` | the applications, driven with real input, with screenshots; then the journal is read from the disk and compared | ease of use |

Nobody outside the project has reviewed the code or been observed using it.

## The quickstart and the documentation (seconds)

Needs QEMU, Python 3, curl. From the root of a clone:

```sh
python3 arm64/docs-test.py
python3 arm64/facts.py --online
python3 arm64/walkthrough.py --clone https://github.com/timetravel0/MBOS.git
```

Expected: `DOCS PASS`, `FACTS PASS` and `WALKTHROUGH PASS: first success after … s`. Screenshots, console and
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
rustc --test --edition 2024 programs/limit-check/src/lib.rs -o limit-check-test && ./limit-check-test
(cd "$stage" && cargo xtask e2e --only mbos --release --tcg --no-net --timeout 600)
```

Expected: `test result: ok` from the first three, and one line PASS or FAIL for each oracle of the third,
where FAIL names a missing capability and does not fail the run; `MBOS MODEL ACCEPTANCE PASS` from
`model-test.py`; `0 failed` from the last. The workflow
[arm64.yml](../.github/workflows/arm64.yml) runs all of it at each change of `arm64/`,
and keeps screenshots and logs.

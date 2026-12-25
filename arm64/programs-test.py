#!/usr/bin/env python3
"""Tries to get programs past arm64/programs.sh that must not enter an image.

usage: python3 arm64/programs-test.py STAGE_DIR
example: python3 arm64/programs-test.py "$(bash arm64/stage.sh)"
output: one line for each try, then PROGRAMS PASS or PROGRAMS FAIL; exit status 0 or 1

STAGE_DIR is a tree staged without MBOS_PROGRAMS; it is left as it was. Needs git and cargo.
"""
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
GOOD = """[package]
name = "probe"
version = "0.1.0"
edition = "2024"
description = "A probe"
[[bin]]
name = "probe"
path = "src/main.rs"
[dependencies]
vibe-rt = { workspace = true }
"""


def run(*args, cwd=None):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True)


def main():
    if len(sys.argv) != 2 or sys.argv[1] in ("-h", "--help"):
        print(__doc__.strip())
        return 0 if sys.argv[1:] in (["-h"], ["--help"]) else 2
    stage, failed = pathlib.Path(sys.argv[1]).resolve(), 0
    with tempfile.TemporaryDirectory(prefix="mbos-programs-test-") as d:
        top = pathlib.Path(d)
        outside = top / "outside"
        (outside / "src").mkdir(parents=True)
        (outside / "Cargo.toml").write_text('[package]\nname = "outside"\nversion = "0.1.0"\nedition = "2024"\n')
        (outside / "src/lib.rs").write_text("")
        second = '[[bin]]\nname = "modeld"\npath = "src/main.rs"\n[dependencies]'
        tries = (
            ("a program as it should be", "probe", GOOD, {}, None),
            ("a second program called modeld", "probe", GOOD.replace("[dependencies]", second), {}, "one program"),
            ("a second program found by its place", "probe", GOOD, {"src/bin/modeld.rs": ""}, "one program"),
            ("one program, called modeld", "probe", GOOD.replace('[[bin]]\nname = "probe"', '[[bin]]\nname = "modeld"'), {},
             "one program"),
            ("a package called otherwise", "probe", GOOD.replace('name = "probe"\nversion', 'name = "other"\nversion'), {},
             "another name"),
            ("a crate from outside the tree", "probe", GOOD + f'outside = {{ path = "{outside}" }}\n', {}, "outside the tree"),
            ("a build script", "probe", GOOD, {"build.rs": "fn main() {}"}, "custom-build"),
            ("the name of a program of the core", "modeld", GOOD, {}, "already has"),
            ("a name that is a path", "../x", GOOD, {}, "small letters"),
            ("a branch instead of a commit", "probe", GOOD, {}, "full commit"),
        )
        before = run("git", "status", "--porcelain", cwd=stage).stdout, (stage / "Cargo.lock").read_bytes()
        for i, (what, name, manifest, more, words) in enumerate(tries):
            repo = top / f"repo{i}"
            for path, text in {"Cargo.toml": manifest, "src/main.rs": "", **more}.items():
                (repo / path).parent.mkdir(parents=True, exist_ok=True)
                (repo / path).write_text(text)
            for c in (["init", "-q"], ["add", "."], ["-c", "user.name=t", "-c", "user.email=t@example.invalid",
                                                    "commit", "-qm", "probe"]):
                subprocess.run(["git", *c], cwd=repo, check=True)
            commit = run("git", "rev-parse", "HEAD", cwd=repo).stdout.strip()
            lock = top / "lock"
            lock.write_text(f"{name} | file://{repo} | {'master' if words == 'full commit' else commit} | \n")
            r = run("bash", str(HERE / "programs.sh"), str(stage), str(lock))
            if words is None:  # accepted: take it out again
                ok = r.returncode == 0 and (stage / "user/probe").is_dir()
                run("rm", "-rf", str(stage / "user/probe"), str(stage / "assets/share/mbos/programs"))
                (stage / "Cargo.lock").write_bytes(before[1])
            else:
                ok = r.returncode == 1 and words in r.stderr
            clean = (run("git", "status", "--porcelain", cwd=stage).stdout, (stage / "Cargo.lock").read_bytes()) == before
            failed += not (ok and clean)
            print(f"{'ok  ' if ok and clean else 'FAIL'} {'accepted' if words is None else 'refused'}: {what}" +
                  ("" if ok else f"\n     {r.returncode} {r.stderr[-300:]}") + ("" if clean else "\n     the tree was changed"))
    print(f"PROGRAMS {'FAIL' if failed else 'PASS'}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

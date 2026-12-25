#!/usr/bin/env python3
"""Makes a demo image of a build, but only if the demo itself works. Not a release.

usage: python3 arm64/demo.py STAGE_DIR [--out DIR] [--keep N]
example: python3 arm64/demo.py "$(MBOS_PROGRAMS=1 bash arm64/stage.sh)"     (then built, see below)
output: the steps of the check, then DEMO MADE and the file, or DEMO BLOCKED, the reason and
        exit status 1; a blocked demo leaves no file, only its screenshots and console

STAGE_DIR is a staged tree on which `cargo xtask build --release` has run. The files that
would be handed out are put together, and arm64/walkthrough.py starts exactly those: it types,
clicks, looks at the screen, sees the question that names what a change affects, has a change
approved by a second person and, if the image has it, runs the program from outside the core.
Only after that is the archive written, with the screenshots of the check in it. The newest N
archives stay in DIR (default 5, in arm64/.demos) and older ones are deleted.

The demo is not signed and not published: .github/workflows/demo.yml keeps it as an artifact
of the run. A release is another thing (docs/RELEASING.md).
"""
import argparse
import datetime
import hashlib
import importlib.util
import json
import pathlib
import shutil
import subprocess
import sys
import tarfile
import tempfile

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
README = """MBOS demo of {date}, from commit {commit}{dirty}

Not a release: not signed, made by a machine after a scripted check. The screenshots of that
check are in checked/, its times in checked/times.json. Research prototype: no real data.

  sha256sum -c SHA256SUMS      (macOS: shasum -a 256 -c SHA256SUMS)
  bash boot.sh --example

Needs QEMU 8 or later. The steps: https://github.com/timetravel0/MBOS/blob/{commit}/docs/QUICKSTART.md
{programs}"""


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def licenses(stage):
    parts = [("MBOS (Apache License 2.0)", ROOT / "LICENSE"), ("vibeOS (MIT)", HERE / "LICENSE.vibeOS")]
    parts += [(f"{f} (SIL Open Font License 1.1)", stage / f"assets/fonts/OFL-{f}.txt") for f in ("Lato", "SourceCodePro")]
    parts += [("Rust core libraries", HERE / "release/LICENSES-RUST.txt")]
    return "\n\n".join(f"=== {name} ===\n{path.read_text(encoding='utf-8')}" for name, path in parts)


def assemble(stage, files, date):
    built = stage / "target/vibeos/release"
    spec = importlib.util.spec_from_file_location("seed", HERE / "seed-image.py")
    seed = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(seed)
    if any(path == "etc/ssl/roots.bin" for path, _ in seed.unpack((built / "system.img").read_bytes())[1]):
        raise ValueError("the image has the certificates of the machine it was built on; build with "
                         "`cargo xtask build --release --ca-bundle EMPTY_FILE`")
    shutil.copy(built / "kernel.bin", files / "mbos-demo-arm64-kernel.bin")
    subprocess.run([sys.executable, str(HERE / "seed-image.py"), str(built / "system.img"), str(HERE / "se-example"),
                    str(files / "mbos-demo-arm64-example.img")], check=True, stdout=subprocess.DEVNULL)
    shutil.copy(HERE / "release/boot.sh", files)
    (files / "LICENSES.txt").write_text(licenses(stage), encoding="utf-8")
    listed = stage / "assets/share/mbos/programs"
    names = [l.split("|") for l in listed.read_text().splitlines()] if listed.exists() else []
    text = "".join(f"\nIt also has {n}, a program from outside the core: {what}. Start it from Agent grants.\n"
                   for n, what in names)
    (files / "README.txt").write_text(README.format(
        date=date, commit=git("rev-parse", "HEAD"), programs=text,
        dirty=" with changes not committed" if git("status", "--porcelain") else ""))
    return [n for n, _ in names]


def main():
    p = argparse.ArgumentParser(add_help=False)
    p.add_argument("-h", "--help", action="store_true")
    p.add_argument("stage", nargs="?")
    p.add_argument("--out", default=str(HERE / ".demos"))
    p.add_argument("--keep", type=int, default=5)
    a = p.parse_args()
    if a.help or not a.stage:
        print(__doc__.strip())
        return 0 if a.help else 2
    if a.keep < 1:
        p.error("--keep must be at least 1")
    stage, out = pathlib.Path(a.stage).resolve(), pathlib.Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    now = datetime.datetime.now(datetime.timezone.utc)
    name = f"mbos-demo-{now:%Y%m%dT%H%M%SZ}-{git('rev-parse', '--short=12', 'HEAD')}"
    evidence = out / "last-check"
    work = pathlib.Path(tempfile.mkdtemp(prefix="mbos-demo-"))
    try:
        files = work / name
        files.mkdir()
        programs = assemble(stage, files, f"{now:%Y-%m-%d}")
        digests = {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(files.iterdir())}
        check = [sys.executable, str(HERE / "walkthrough.py"), "--files", str(files), "--approval", "--out", str(evidence)]
        if "limit-check" in programs:
            check += ["--program", "limit-check"]
        passed = subprocess.run(check).returncode == 0
        if not passed:
            why = json.loads((evidence / "times.json").read_text())["failed"]
            raise ValueError(f"the check did not pass: {why}")
        if digests != {f.name: hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(files.iterdir())}:
            raise ValueError("the files changed while they were checked")
        shutil.copytree(evidence, files / "checked", ignore=shutil.ignore_patterns("console.log"))
        (files / "SHA256SUMS").write_text("".join(f"{d}  {n}\n" for n, d in digests.items()))
        with tarfile.open(work / "demo.tar.gz", "w:gz") as tar:
            tar.add(files, arcname=name)
        shutil.move(work / "demo.tar.gz", out / f"{name}.tar.gz")
    except (OSError, ValueError, subprocess.CalledProcessError) as e:
        print(f"DEMO BLOCKED: {e}\nNo file was made. What the check saw, if it ran: {evidence}")
        return 1
    finally:
        shutil.rmtree(work, ignore_errors=True)
    for old in sorted(out.glob("mbos-demo-*.tar.gz"))[:-a.keep]:
        old.unlink()
        print(f"deleted the older {old.name}")
    print(f"DEMO MADE: {out / name}.tar.gz")
    return 0


if __name__ == "__main__":
    sys.exit(main())

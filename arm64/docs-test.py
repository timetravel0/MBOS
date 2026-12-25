#!/usr/bin/env python3
"""Checks the front-door documents against the repository, so that they cannot rot unnoticed.

usage: python3 arm64/docs-test.py [--offline]
example: python3 arm64/docs-test.py
output: a line for each problem, then DOCS PASS or DOCS FAIL; exit status 0 or 1

It checks that
  - links between files, and to headings, lead somewhere, in every document
  - each command in a shell block or in backticks of the front-door pages names a file that
    exists and options that the file knows
  - bold words of the README steps and of the quickstart, which are what one reads on the
    screen, are written in the programs or in the example
  - every script answers --help with its use, an example and what it prints
  - the help of quickstart.sh names the workflow in order
  - scripts say what is missing in plain words, without a stack trace
  - facts that several documents state are those of project.json (arm64/facts.py)
  - limits stated in docs/LIMITS.md are the ones in the code
  - the example repacks into the published image as the kitchen thread does, to the same bytes
    as the published demo image (needs the network once; not with --offline)
It does not check that a sentence is true: the claim log in docs/maturity-audit-se.md does.
"""
import hashlib
import importlib.util
import pathlib
import re
import subprocess
import sys
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
FRONT = ["README.md", "docs/QUICKSTART.md", "docs/GLOSSARY.md", "docs/COMPARISON.md", "docs/LIMITS.md",
         "docs/TESTING.md", "docs/SCOREBOARD.md", "docs/PROGRAMS.md", "docs/HARDWARE.md", "docs/FAILURES.md"]
SCRIPTS = ["quickstart.sh", "arm64/run.sh", "arm64/stage.sh", "arm64/verify-upstream.sh",
           "arm64/host-app-tests.sh", "arm64/model-test.py", "arm64/challenge/compare.py", "arm64/seed-image.py",
           "arm64/walkthrough.py", "arm64/docs-test.py", "arm64/facts.py", "arm64/demo.py", "arm64/programs.sh", "arm64/programs-test.py",
           "arm64/challenge/scoreboard.py", "arm64/release/boot.sh", "arm64/release/build.sh",
           "arm64/release/sign.sh", "arm64/release/sbom.py"]
problems = []
OUT = tempfile.TemporaryDirectory(prefix="mbos-docs-")


def bad(what):
    problems.append(what)
    print("FAIL " + what)


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def tracked(*patterns):
    out = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", *patterns], cwd=ROOT, check=True,
                         capture_output=True, text=True).stdout
    return [p for p in out.splitlines() if (ROOT / p).is_file()]


def prose(text):
    return re.sub(r"```.*?```", "", text, flags=re.S)


def anchors(text):
    found = set()
    for h in re.findall(r"^#+ (.*)$", prose(text), re.M):
        h = re.sub(r"\[([^]]*)\]\([^)]*\)", r"\1", h)
        found.add(re.sub(r"[^\w\- ]", "", h.lower()).strip().replace(" ", "-"))
    return found


def module(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), ROOT / f"arm64/{name}.py")
    loaded = importlib.util.module_from_spec(spec)
    sys.dont_write_bytecode = True
    spec.loader.exec_module(loaded)
    return loaded


def links():
    n = 0
    for doc in tracked("*.md"):
        text = prose(read(doc))
        for target in re.findall(r"\]\(([^)\s]+)\)", re.sub(r"`[^`]*`", "", text)):
            if re.match(r"[a-z]+:", target):
                continue
            n += 1
            path, _, anchor = target.partition("#")
            file = (ROOT / doc).parent / path if path else ROOT / doc
            if not file.exists():
                bad(f"{doc}: link to {target}, which does not exist")
            elif anchor and file.suffix == ".md" and anchor not in anchors(file.read_text(encoding="utf-8")):
                bad(f"{doc}: link to {target}: no such heading")
    print(f"ok   {n} links between files")


def commands():
    n = 0
    options = {s: read(s) for s in SCRIPTS}
    xtask = "\n".join(read(p) for p in tracked("arm64/patches/*.patch")) + read("arm64/mbos/xtask/e2e_mbos.rs")
    for doc in FRONT + ["docs/USAGE.md", "docs/RELEASING.md", "docs/RELEASE_NOTES.md", "CONTRIBUTING.md"]:
        text = read(doc)
        blocks = re.findall(r"```sh\n(.*?)```", text, re.S) + re.findall(r"`([^`\n]+)`", prose(text))
        for line in "\n".join(blocks).splitlines():
            for script, rest in re.findall(r"(?:bash|python3) ([\w./-]+\.(?:sh|py))([^#;|)]*)", line):
                n += 1
                known = "arm64/release/boot.sh" if script == "boot.sh" else script
                if known not in options:
                    bad(f"{doc}: `{script}` is not a script this test knows")
                    continue
                for option in re.findall(r"(?<!\S)--[a-z-]+", rest):
                    if option not in options[known]:
                        bad(f"{doc}: {script} has no option {option}")
            for phase in re.findall(r"xtask e2e --only (\S+)", line):
                if f"|{phase}" not in xtask:
                    bad(f"{doc}: no phase {phase} in xtask e2e")
    print(f"ok   {n} commands in the documents")


def screen():
    sources = "\n".join(read(p) for p in tracked("arm64/mbos/user/*.rs", "arm64/patches/*.patch", "arm64/se-example/*"))
    sources = sources.replace("\\u{2026}", "\u2026").replace("\\u{201c}", "\u201c")
    n = 0
    steps = read("README.md").split("## Quickstart")[1].split("\n## ")[0]
    for doc, text in (("README.md", steps), ("docs/QUICKSTART.md", read("docs/QUICKSTART.md"))):
        text = re.sub(r"<!-- generated.*?<!-- end -->", "", text, flags=re.S)  # not words of the screen
        words = re.findall(r"\*\*([^*]+)\*\*", prose(text)) + re.findall(r"(?<!\*)\*([^*\n]+)\*(?!\*)", prose(text))
        for word in words:
            word = " ".join(word.split())
            if word.startswith("[") or word.endswith((".", ":")) and not word.endswith("...") or re.fullmatch(r"Ctrl\+\w", word):
                continue
            n += 1
            if word.lower() not in sources.lower():
                bad(f"{doc}: \"{word}\" is not a text of the programs or of the example")
    print(f"ok   {n} words of the screen")


def run(script, *args, **kw):
    tool = "bash" if script.endswith(".sh") else sys.executable
    return subprocess.run([tool, str(ROOT / script), *args], capture_output=True, text=True, timeout=60, **kw)


def helps():
    for script in SCRIPTS:
        r = run(script, "--help")
        text = r.stdout.lower()
        if r.returncode or r.stderr:
            bad(f"{script} --help: exit status {r.returncode} {r.stderr[:80]}")
        for need, ways in {"how to call it": ("usage", "bash "), "what it prints": ("output",),
                           "an example": ("example", script.split("/")[-1])}.items():
            if not any(w in text for w in ways):
                bad(f"{script} --help does not say {need}")
    text = run("quickstart.sh", "--help").stdout
    at = [text.find(f"\n  {w} ") for w in ("create", "reference", "baseline", "change", "impact", "approve")]
    if -1 in at or at != sorted(at):
        bad("quickstart.sh --help: the workflow is not there in order")
    print(f"ok   {len(SCRIPTS)} scripts explain themselves")


def facts():
    module("facts").check(bad=bad)
    print("ok   facts as in project.json")


def errors():
    empty = {"PATH": "/usr/bin:/bin", "HOME": "/nonexistent"}
    for script, args, status, words in (
            ("quickstart.sh", ["start"], 1, "--help"),
            ("arm64/run.sh", ["--se-example", "--disk", "x.img"], 1, "own data disk"),
            ("arm64/seed-image.py", ["README.md", "arm64/se-example", "/nonexistent/x"], 1, "Nothing was written"),
            ("arm64/seed-image.py", [], 2, "usage"),
            ("arm64/model-test.py", [], 2, "usage"),
            ("arm64/release/sign.sh", [], 2, "usage"),
            ("arm64/release/sign.sh", ["v0", "/nonexistent/key", "a@b"], 1, "Nothing was signed"),
            ("arm64/release/build.sh", ["1.0"], 1, "VERSION is like"),
            ("arm64/challenge/scoreboard.py", ["--walkthrough", "/nonexistent"], 1, "First run"),
            ("arm64/programs.sh", ["/nonexistent"], 1, "not a staged tree"),
            ("arm64/demo.py", [], 2, "usage"),
            ("arm64/demo.py", ["/nonexistent", "--out", OUT.name], 1, "No file was made"),
            ("arm64/release/boot.sh", ["--demo"], 1, "")):
        r = run(script, *args, cwd=ROOT, env=empty)
        said = r.stdout + r.stderr
        if r.returncode != status or words not in said or "Traceback" in said:
            bad(f"{script} {' '.join(args)}: exit status {r.returncode}, said {said[-200:]!r}")
    print("ok   errors in plain words")


def limits():
    code = {f: read(f"arm64/mbos/model/src/{f}.rs") for f in ("lib", "semantic", "baseline", "bundle", "proto")}
    text = read("docs/LIMITS.md")
    for file, line, said in (
            ("lib", "MAX_JOURNAL: u64 = 64 * 1024 * 1024", "| 64 MB;"),
            ("lib", "MAX_TEXT: usize = 1024 * 1024", "| 1 MB |"),
            ("semantic", "MAX_PROPERTIES: usize = 32", "| 32, each value up to 1,024 bytes |"),
            ("semantic", "MAX_VALUE: usize = 1024", "| 32, each value up to 1,024 bytes |"),
            ("proto", "MAX_ENTRIES: usize = 256", "| 256; beyond"),
            ("baseline", "MAX_PER_PERSON: usize = 64", "| 64 for each person |"),
            ("bundle", "MAX_BUNDLE: usize = 8 * 1024 * 1024", "| 8 MB |")):
        if line not in code[file] or said not in text:
            bad(f"docs/LIMITS.md: {said!r} and `{line}` of {file}.rs do not agree")
    if ".take(4)" not in read("arm64/mbos/user/objects/src/main.rs") or "the first 4 others" not in text:
        bad("docs/LIMITS.md: persons offered when sharing")
    print("ok   limits as in the code")


def image():
    seed = module("seed-image")
    script = read("quickstart.sh")
    version = re.search(r"^version=(\S+)", script, re.M)[1]
    system_sha = re.search(r"^system_sha=(\w+)", script, re.M)[1]
    demo_sha = re.search(rf"mbos-{re.escape(version)}-arm64-demo\.img` \| `(\w+)`", read("docs/ROADMAP.md"))
    name = f"mbos-{version}-arm64-system.img"
    local = ROOT / "arm64/.quickstart" / name
    data = local.read_bytes() if local.exists() else urllib.request.urlopen(
        f"https://github.com/timetravel0/MBOS/releases/download/{version}/{name}", timeout=60).read()
    if hashlib.sha256(data).hexdigest() != system_sha:
        return bad(f"{name}: not the digest in quickstart.sh")
    made, _ = seed.reseed(data, ROOT / "arm64/thread-demo")
    if not demo_sha or hashlib.sha256(made).hexdigest() != demo_sha[1]:
        bad("the system image with the kitchen thread is not the published demo image")
    print("ok   the example goes into the published image the way the release does it")


def main():
    if sys.argv[1:] and sys.argv[1:] != ["--offline"]:
        print(__doc__.strip())
        return 0 if sys.argv[1] in ("-h", "--help") else 2
    for check in (links, commands, screen, facts, helps, errors, limits) + (() if sys.argv[1:] else (image,)):
        check()
    print(f"DOCS {'FAIL: ' + str(len(problems)) + ' problems' if problems else 'PASS'}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

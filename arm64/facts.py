#!/usr/bin/env python3
"""One source for the facts that several documents state: project.json. Checks the others.

usage: python3 arm64/facts.py [--write] [--logs DIR] [--online]

  (nothing)    checks the documents and scripts of this checkout against project.json
  --write      first writes the generated tables again (README, TESTING, SCOREBOARD)
  --logs DIR   also: the numbers in the test logs in DIR are those of project.json. The logs
               are the ones .github/workflows/arm64.yml writes in target/mbos-evidence
  --online     also: the release page says the same (published, signed or not)

example: python3 arm64/facts.py --write
output:  a line for each fact that disagrees, then FACTS PASS or FACTS FAIL; exit status 0 or 1

arm64/docs-test.py runs the first check too. To change a fact, change project.json, then --write.
The timings of docs/SCOREBOARD.md come from arm64/challenge/scoreboard.json, which
arm64/challenge/scoreboard.py --save writes.
"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
STATES = ("shipped", "in progress", "planned", "not planned")
TIERS = ("fully supported", "best effort", "unsupported")
# Documents that are history or somebody's draft: they say what was true on their date.
HISTORY = re.compile(r"docs/(launch-|claude-prompt-|opus-prompt-|superpowers/|adr/|maturity-audit)")


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def table(head, rows):
    lines = [head, ["---"] * len(head), *rows]
    return "\n".join("| " + " | ".join(str(c) for c in line) + " |" for line in lines)


def status(facts, _):
    return table(["Area", "State", "Limits"], [[s["area"], f"**{s['state']}**", s["limits"]] for s in facts["status"]])


def hosts(facts, _):
    return table(["Your computer", "Tier", "Why"], [[h["name"], f"**{h['tier']}**", h["why"]] for h in facts["hosts"]])


def tests(facts, _):
    t = facts["tests"]
    return f"Measured on {t['measured']}, all passing except where said; each run of the workflow compares them again.\n\n" + table(
        ["Suite", "Result"],
        [["Model, host tests", t["model_host"]], ["Model, random histories", t["random_histories"]],
         ["ASOT Challenge Suite", f"{t['oracles_pass']} single oracles pass, {t['oracles_missing']} capabilities are "
                                  "missing and say so; no scenario passes as a whole"],
         ["Service acceptance", f"{t['service_checks']} checks"],
         ["Desktop end to end", f"{t['desktop_checks']} checks, {t['desktop_mbos_checks']} of them on MBOS's applications"],
         ["Kitchen thread, desktop", f"{t['kitchen_checks']} checks"]])


def scoreboard(_, score):
    c, m = score["copies"], score["mbos"]
    return table(
        ["Question", "Measure", "Folder of copies", "MBOS", "Better"],
        [["What is affected?", "documents that follow, found", f"{c['affected_found']} of {m['affected_found']}",
          f"{m['affected_found']} of {m['affected_found']}", "MBOS"],
         ["", "agreed value mixed with those to change", c["kept_on_purpose_not_told_apart"],
          m["kept_on_purpose_not_told_apart"], "MBOS"],
         ["", "time to the answer, everything open", f"{c['search_seconds']} s, a program", f"{m['impact_seconds']} s, "
          f"{m['impact_actions']} actions on the desktop", "copies"],
         ["", "time to the answer, from nothing", "no start needed",
          f"{m['seconds_from_start_to_impact']} s: start, account, baseline, change", "copies"],
         ["", f"{c['many_named']:,} followers among {c['many_files']:,} documents", f"all named, in {c['many_seconds']} s",
          "none named: a list ends at 256, and says so (by its code and tests, not in this run)", "copies"],
         ["What can drift?", "copies of the figure that should follow it", c["copies_that_should_follow"],
          f"{m['copies_that_should_follow']}, in the prose of the parameter itself", "MBOS"],
         ["", "files to open and correct after the change", c["files_to_edit"], "1", "MBOS"],
         ["What does the baseline hold?", "changed since", f"{c['baseline_files_that_differ']} files differ, in "
          f"{c['baseline_compare_seconds']} s", f"1 changed, 2 whose link moved; {m['baseline_seconds']} s, "
          f"{m['baseline_actions']} actions", "copies on time, MBOS on the reason"],
         ["Who approved what, when?", "found in what is kept", f"{c['approvals_found']}: nothing records it unless "
          "somebody keeps a register", f"proposer, approver, day and hour, without the year; {m['approval_seconds']} s, "
          f"{m['approval_actions']} actions", "MBOS"]])


BLOCKS = {"status": ("README.md", status), "hosts": ("docs/QUICKSTART.md", hosts), "tests": ("docs/TESTING.md", tests),
          "scoreboard": ("docs/SCOREBOARD.md", scoreboard)}


def block(name):
    begin = f"<!-- generated from {'arm64/challenge/scoreboard.json' if name == 'scoreboard' else 'project.json'}: " \
            f"python3 arm64/facts.py --write ({name}) -->"
    return re.compile(re.escape(begin) + r"\n(.*?)\n?<!-- end -->", re.S), begin


def generated(facts, score, write, bad):
    for name, (path, make) in BLOCKS.items():
        pattern, begin = block(name)
        text, want = read(path), make(facts, score)
        found = pattern.search(text)
        if not found:
            bad(f"{path}: the generated table \"{name}\" is not there")
        elif found[1] != want:
            if write:
                new = text[:found.start()] + f"{begin}\n{want}\n<!-- end -->" + text[found.end():]
                (ROOT / path).write_text(new, encoding="utf-8")
                print(f"wrote {path} ({name})")
            else:
                bad(f"{path}: the table \"{name}\" is not what its source says: python3 arm64/facts.py --write")


def stated(facts, bad):
    """Every place that states a fact in its own words. Each must be there, and right."""
    r, t = facts["release"], facts["tests"]
    for path, pattern, want in (
            ("quickstart.sh", r"^version=(\S+)", r["published"]),
            ("quickstart.sh", r"release once \((\d+) MB", r["quickstart_download_mb"]),
            ("docs/QUICKSTART.md", r"published release \((\d+) MB\)", r["quickstart_download_mb"]),
            ("README.md", r"v=(v\S+)", r["published"]),
            ("README.md", r"[Aa]bout (\d+) MB,", r["whole_download_mb"]),
            ("docs/LIMITS.md", r"`(v[\d.]+-research\.\d+)` is a \*\*prerelease", r["published"]),
            ("docs/RELEASE_NOTES.md", r"^# MBOS (v\S+)", r["prepared"]),
            ("CHANGELOG.md", r"^## (v\S+) \(prepared", r["prepared"]),
            ("arm64/walkthrough.py", r'"--budget", type=float, default=(\d+)', facts["quickstart_budget_s"])):
        found = re.findall(pattern, read(path), re.M)
        if not found:
            bad(f"{path}: the statement of {want} is not found; was the sentence changed? (/{pattern}/)")
        for said in found:
            if said != str(want):
                bad(f"{path}: says {said}, project.json says {want}")
    unsigned = {"README.md": "**Not signed yet:**", "docs/LIMITS.md": "**prerelease without a signature**"}
    for path, words in unsigned.items():
        if (words in read(path)) == r["published_signed"]:
            bad(f"{path}: \"{words}\" does not agree with published_signed in project.json")
    # The same numbers in the words of any other document that is not history.
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "*.md"], cwd=ROOT, check=True,
                            capture_output=True, text=True).stdout.split("\n")
    for path in (p for p in listed if p and not HISTORY.match(p) and p not in ("docs/ROADMAP.md", "CHANGELOG.md")
                 and (ROOT / p).is_file()):
        text = read(path)
        for pattern, want in ((r"(\d+) (?:model host tests|host tests of the model)", t["model_host"]),
                              (r"(\d+) (?:service |model )?acceptance checks", t["service_checks"]),
                              (r"(\d+) desktop (?:end-to-end )?checks", t["desktop_checks"]),
                              (r"(\d+) passing oracles", t["oracles_pass"])):
            for said in re.findall(pattern, text):
                if said != str(want):
                    bad(f"{path}: says {said} where project.json says {want}")
        for said in set(re.findall(r"v\d+\.\d+\.\d+-research\.\d+", text)) - {r["published"], r["prepared"]}:
            bad(f"{path}: names {said}, which project.json does not know")


def sources(facts, bad):
    for s in facts["status"]:
        if s["state"] not in STATES or not s["limits"]:
            bad(f"project.json: \"{s['area']}\" needs a state of {', '.join(STATES)}, and its limits")
    plan = read("docs/ROADMAP.md")
    for s in facts["status"]:
        if s["state"] == "planned" and f"| {s['area']} |" not in plan:
            bad(f"docs/ROADMAP.md: no need \"{s['area']}\", which project.json calls planned")


def verify_says(facts, bad):
    """What `quickstart.sh --verify` says of each computer, asked with a false uname."""
    with tempfile.TemporaryDirectory(prefix="mbos-facts-") as d:
        for h in facts["hosts"]:
            if h["tier"] not in TIERS:
                bad(f"project.json: {h['name']}: no such tier")
            system, machine, *wsl = h["uname"].split()
            fake = pathlib.Path(d) / "uname"
            fake.write_text(f"#!/bin/sh\ncase $1 in -s) echo '{system}';; -m) echo '{machine}';; "
                            f"-r) echo '6.0{'-microsoft-standard' if wsl else ''}';; *) echo '{system} {machine}';; esac\n")
            fake.chmod(0o755)
            env = dict(os.environ, PATH=f"{d}:{os.environ['PATH']}")
            said = subprocess.run(["bash", str(ROOT / "quickstart.sh"), "--verify"], env=env, capture_output=True, text=True)
            if f"{h['name']}: {h['tier']} ({h['why']})" not in said.stdout:
                bad(f"quickstart.sh --verify on {h['uname']}: does not say \"{h['tier']} ({h['why']})\"")
            if h["tier"] == "unsupported" and said.returncode != 1:
                bad(f"quickstart.sh --verify on {h['uname']}: must end with exit status 1")


def logs(facts, directory, bad):
    t, d = facts["tests"], pathlib.Path(directory)

    def log(name):
        try:
            return (d / name).read_text(encoding="utf-8", errors="replace")
        except OSError:
            bad(f"{name} is not in {directory}")
            return ""

    host, desk = log("host-tests.log"), log("e2e.log")
    passed = [int(n) for n in re.findall(r"test result: ok\. (\d+) passed", host)]
    oracles = log("challenge.log")
    for name, got in (
            ("model_host", passed[0] if passed else None),
            ("random_histories", passed[-1] if passed else None),
            ("oracles_pass", len(re.findall(r"\bPASS ASC-", oracles))),
            ("oracles_missing", len(re.findall(r"\bFAIL ASC-", oracles))),
            ("service_checks", len(re.findall(r"^ok   ", log("model-acceptance.log"), re.M))),
            ("desktop_checks", next(iter(re.findall(r"e2e PASSED \((\d+) checks", desk)), None)),
            ("desktop_mbos_checks", next(iter(re.findall(r"e2e mbos: (\d+) checks, 0 failed", desk)), None)),
            ("kitchen_checks", next(iter(re.findall(r"e2e PASSED \((\d+) checks", log("thread-demo.log"))), None))):
        if str(got) != str(t[name]):
            bad(f"the test logs say {name} = {got}, project.json says {t[name]}")


def online(facts, bad):
    r = facts["release"]
    ask = urllib.request.Request("https://api.github.com/repos/timetravel0/MBOS/releases?per_page=100")
    if os.environ.get("GH_TOKEN"):
        ask.add_header("Authorization", "Bearer " + os.environ["GH_TOKEN"])
    releases = {x["tag_name"]: x for x in json.load(urllib.request.urlopen(ask, timeout=60)) if not x["draft"]}
    if r["published"] not in releases:
        return bad(f"the release page has no {r['published']}")
    files = {f["name"]: f["size"] for f in releases[r["published"]]["assets"]}
    if ("SHA256SUMS.sig" in files) != r["published_signed"]:
        bad("published_signed in project.json and the files of the release page do not agree")
    if r["prepared"] in releases:
        bad(f"{r['prepared']} is published; project.json still calls it prepared")
    base = f"mbos-{r['published']}-arm64-"
    for name, wanted in (("quickstart_download_mb", (base + "kernel.bin", base + "system.img")),
                         ("whole_download_mb", tuple(files))):
        size = round(sum(files.get(f, 0) for f in wanted) / 1e6)
        if abs(size - r[name]) > 1:
            bad(f"the files of the release page are {size} MB; {name} in project.json is {r[name]}")


def check(write=False, log_directory=None, ask_online=False, bad=None):
    problems = []
    bad = bad or (lambda what: (problems.append(what), print("FAIL " + what)))
    facts = json.loads(read("project.json"))
    score = json.loads(read("arm64/challenge/scoreboard.json"))
    generated(facts, score, write, bad)
    stated(facts, bad)
    sources(facts, bad)
    verify_says(facts, bad)
    if log_directory:
        logs(facts, log_directory, bad)
    if ask_online:
        online(facts, bad)
    return problems


def main():
    args = sys.argv[1:]
    where = None
    if "--logs" in args:
        at = args.index("--logs")
        where = args[at + 1] if at + 1 < len(args) else None
        del args[at:at + 2]
    if set(args) - {"--write", "--online"} or ("--logs" in sys.argv and not where):
        print(__doc__.strip())
        return 0 if args in (["-h"], ["--help"]) else 2
    problems = check("--write" in args, where, "--online" in args)
    print(f"FACTS {'FAIL: ' + str(len(problems)) + ' problems' if problems else 'PASS'}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

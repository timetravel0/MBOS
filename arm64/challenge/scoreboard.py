#!/usr/bin/env python3
"""One change of one engineering parameter, answered from a folder of copies and from MBOS.

usage: python3 arm64/challenge/scoreboard.py [--walkthrough TIMES.json] [--save]
example: python3 arm64/walkthrough.py --approval && python3 arm64/challenge/scoreboard.py
output: the two ways side by side, one line for each measure; with --save the same in
        arm64/challenge/scoreboard.json, which docs/SCOREBOARD.md is checked against

The task is that of docs/QUICKSTART.md: a drone's battery goes from 190 to 170 Wh. Which
documents are affected? What does the baseline PDR hold? Who approved what, and when?

  copies  the documents of arm64/se-example as real .docx and .xlsx files in a folder. The
          rule is mechanical: wherever the example has a link, the file holds a copy of the
          figures of the document it links to, and no link. The baseline is a copy of the
          folder. The search reads every file and looks for the number, as a desktop search does
  MBOS    the times.json of arm64/walkthrough.py --approval: the desktop, driven by a script
          with mouse and keyboard

The seconds of the two ways are not the same thing: a search by a program against a desktop with
the pauses of a script. No person was timed. Links between workbooks, or fields between
documents, would remove copies; they are not measured here (compare.py, row A4, is close).
"""
import argparse
import json
import pathlib
import re
import shutil
import sys
import tempfile
import time
import zipfile
from xml.sax.saxutils import escape

HERE = pathlib.Path(__file__).resolve().parent
EXAMPLE = HERE.parent / "se-example"
OLD, NEW, SOURCE = "190", "170", "01-battery-capacity"
MANY = 10_000
W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
S = 'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"'
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
RELS = ('<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="%s/%s" Target="%s"/></Relationships>')
TYPES = ('<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
         '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
         '<Default Extension="xml" ContentType="application/xml"/>%s</Types>')
KIND = '<Override PartName="/%s" ContentType="application/vnd.openxmlformats-officedocument.%s+xml"/>'


def example():
    """name -> (title, text, fields, links) of each document of the example."""
    docs = {}
    for path in sorted(EXAMPLE.glob("*.txt")):
        lines = path.read_text(encoding="utf-8").splitlines()
        fields = [l.split(" ", 2)[1:] for l in lines if l.startswith("@field ")]
        links = [l.split(" ")[1:] for l in lines if l.startswith("@link ")]
        text = "\n".join(l for l in lines[1:] if not l.startswith("@")).strip()
        docs[path.stem] = (lines[0], text, fields, [(n, t.removesuffix(".txt"), how) for n, t, how in links])
    return docs


def docx(path, paragraphs):
    body = "".join(f"<w:p><w:r><w:t>{escape(p)}</w:t></w:r></w:p>" for p in paragraphs)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", TYPES % (KIND % ("word/document.xml", "wordprocessingml.document.main")))
        z.writestr("_rels/.rels", RELS % (R, "officeDocument", "word/document.xml"))
        z.writestr("word/document.xml", f"<w:document {W}><w:body>{body}</w:body></w:document>")


def xlsx(path, rows):
    def cell(v):
        return f"<c><v>{v}</v></c>" if re.fullmatch(r"\d+", v) else \
            f'<c t="inlineStr"><is><t>{escape(v)}</t></is></c>'
    data = "".join("<row>" + "".join(map(cell, r)) + "</row>" for r in rows)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", TYPES % (KIND % ("xl/workbook.xml", "spreadsheetml.sheet.main") +
                                                   KIND % ("xl/worksheets/sheet1.xml", "spreadsheetml.worksheet")))
        z.writestr("_rels/.rels", RELS % (R, "officeDocument", "xl/workbook.xml"))
        z.writestr("xl/_rels/workbook.xml.rels", RELS % (R, "worksheet", "worksheets/sheet1.xml"))
        z.writestr("xl/workbook.xml", f'<workbook {S} xmlns:r="{R}"><sheets>'
                                      '<sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>')
        z.writestr("xl/worksheets/sheet1.xml", f"<worksheet {S}><sheetData>{data}</sheetData></worksheet>")


def words(path):
    """The text of an office file, one item for each paragraph or cell."""
    with zipfile.ZipFile(path) as z:
        part = "word/document.xml" if path.suffix == ".docx" else "xl/worksheets/sheet1.xml"
        return re.findall(r"<(?:w:t|t|v)>([^<]*)</", z.read(part).decode())


def search(folder, number):
    """file -> how many times `number` stands in it as a number of its own."""
    found = {}
    for path in sorted(p for p in folder.rglob("*") if p.suffix in (".docx", ".xlsx")):
        n = sum(len(re.findall(rf"(?<![\d.]){number}(?![\d.]*\d)", w)) for w in words(path))
        if n:
            found[path.relative_to(folder).as_posix()] = n
    return found


def write(folder, docs, capacity, only=None):
    """The example as files that copy instead of linking; parameters and budgets are workbooks."""
    for name, (title, text, fields, links) in docs.items():
        if only and name not in only:
            continue
        def value(k, v):
            return capacity if k == "capacity_wh" else v
        rows = [[k, value(k, v)] for k, v in fields]
        for _, target, _ in links:
            rows += [[k, value(k, v)] for k, v in docs[target][2] if v.isdigit()]
        if name in (SOURCE, "03-power-budget"):
            xlsx(folder / f"{name}.xlsx", [[title], [text], *rows])
        else:
            docx(folder / f"{name}.docx", [title, *text.split("\n"), *(f"{k}: {v}" for k, v in rows)])


def copies(docs):
    top = pathlib.Path(tempfile.mkdtemp(prefix="mbos-scoreboard-"))
    try:
        now = top / "now"
        now.mkdir()
        write(now, docs, OLD)
        shutil.copytree(now, top / "PDR")
        start = time.perf_counter()
        found = search(now, OLD)
        seconds = time.perf_counter() - start
        live = {n for n, d in docs.items() if any(t == SOURCE and how == "live" for _, t, how in d[3])}
        pinned = {n for n, d in docs.items() if any(t == SOURCE and how == "pinned" for _, t, how in d[3])}
        indirect = {n for n, d in docs.items() if any(t in live for _, t, _ in d[3])} - live - {SOURCE}
        hits = {f.split(".")[0] for f in found}
        # The change: the source, then each follower a person remembers; before that all are stale.
        write(now, docs, NEW, only={SOURCE})
        stale = sum(f.split(".")[0] in live for f in search(now, OLD))
        write(now, docs, NEW, only=live | {SOURCE})
        start = time.perf_counter()
        differ = [p.name for p in sorted(now.iterdir()) if p.read_bytes() != (top / "PDR" / p.name).read_bytes()]
        compared = time.perf_counter() - start
        approvals = search(top, "approved")
        crowd = top / "many"
        crowd.mkdir()
        for i in range(MANY):
            docx(crowd / f"{i:05}.docx", [f"Report {i}", f"capacity_wh: {OLD if i % 10 == 0 else 200 + i % 700}"])
        start = time.perf_counter()
        named = len(search(crowd, OLD))
        crowded = time.perf_counter() - start
    finally:
        shutil.rmtree(top)
    return {
        "search_seconds": round(seconds, 3),
        "affected_found": len(hits & live), "affected_missed": len(indirect - hits),
        "kept_on_purpose_not_told_apart": len(hits & pinned),
        "copies_that_should_follow": sum(found.values()) - 1 - sum(
            n for f, n in found.items() if f.split(".")[0] in pinned),
        "files_to_edit": 1 + len(live), "stale_until_edited": stale,
        "baseline_compare_seconds": round(compared, 4), "baseline_files_that_differ": len(differ),
        "approvals_found": len(approvals),  # none by construction: nobody wrote one
        "many_files": MANY, "many_named": named, "many_seconds": round(crowded, 1)}


def mbos(docs, times):
    run = json.loads(pathlib.Path(times).read_text())
    if run["failed"]:
        sys.exit(f"scoreboard: the walkthrough of {times} failed: {run['failed']}")
    at = {name: (seconds, actions) for seconds, name, actions in run["steps"]}

    def between(a, b):
        found = [next((v for n, v in at.items() if n.startswith(x)), None) for x in (a, b)]
        if None in found:
            sys.exit(f"scoreboard: {times} lacks a step; run: python3 arm64/walkthrough.py --approval")
        return round(found[1][0] - found[0][0], 1), found[1][1] - found[0][1]

    first = next(iter(at.values()))[0]
    question = between("4 baseline", "5 the question")
    baseline = between("5 saved", "6 what differs")
    approval = between("Ada approved it", "who approved what")
    text = "\n".join(d[1] for d in docs.values())
    return {
        "files": run["files"], "seconds_from_start_to_impact": run["seconds_to_first_success"],
        "seconds_to_desktop": first,
        "impact_seconds": question[0], "impact_actions": question[1],
        # The walkthrough stops unless the service says "3 affected, 1 pinned not affected".
        "affected_found": 3, "affected_missed": 0, "kept_on_purpose_not_told_apart": 0,
        # The figure written in prose, in the parameter itself: MBOS does not see it.
        "copies_that_should_follow": len(re.findall(rf"\b{OLD}\b", text)),
        "baseline_seconds": baseline[0], "baseline_actions": baseline[1],
        "approval_seconds": approval[0], "approval_actions": approval[1]}


def main():
    p = argparse.ArgumentParser(add_help=False)
    p.add_argument("-h", "--help", action="store_true")
    p.add_argument("--walkthrough", default=str(HERE.parent / ".quickstart/walkthrough/times.json"))
    p.add_argument("--save", action="store_true")
    a = p.parse_args()
    if a.help:
        print(__doc__.strip())
        return 0
    if not pathlib.Path(a.walkthrough).is_file():
        print(f"scoreboard: {a.walkthrough} is not there. First run: python3 arm64/walkthrough.py --approval",
              file=sys.stderr)
        return 1
    docs = example()
    result = {"copies": copies(docs), "mbos": mbos(docs, a.walkthrough)}
    for way, measures in result.items():
        print(way)
        for name, value in measures.items():
            print(f"  {name.replace('_', ' '):38} {value}")
    if a.save:
        (HERE / "scoreboard.json").write_text(json.dumps(result, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())

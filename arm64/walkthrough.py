#!/usr/bin/env python3
"""Walks docs/QUICKSTART.md on the real desktop in QEMU, with a mouse and a keyboard, and times it.

usage: python3 arm64/walkthrough.py [--clone FROM | --stage DIR | --files DIR] [--approval]
                    [--program NAME] [--pause SECONDS] [--budget SECONDS] [--out DIR]

  (nothing)       runs `bash quickstart.sh --fresh` of this checkout: the published release
  --clone FROM    first clones FROM (an address or a path) into an empty directory and works
                  there: the path of a new reader. The clone and the download are timed too
  --stage DIR     uses the kernel and system image built in DIR (arm64/stage.sh, then
                  `cargo xtask build --release`) in place of the published ones
  --files DIR     boots exactly the files in DIR (a kernel, an example image, boot.sh)
  --approval      then the part "Approval" of the quickstart, with a second person, who
                  approves; and the question who approved what, and when
  --program NAME  then a program from outside the core (programs/, docs/PROGRAMS.md): it is
                  given Battery capacity with a minimum, and its finding is approved. Only
                  limit-check is known
  --pause N       waits N seconds before each action, for the time a person takes to read
  --budget N      fails if the question that names what a change affects comes later than N
                  seconds after the start (default 300)
  --out DIR       where the screenshots, the console and times.json go
                  (default arm64/.quickstart/walkthrough)

example: python3 arm64/walkthrough.py --clone https://github.com/timetravel0/MBOS.git
output:  one line per step with the seconds since the start and the actions so far (a click, a
         key combination or a text typed is one), then WALKTHROUGH PASS or FAIL and the
         reason; exit status 0 or 1. A step also fails if the screen shows nothing new. The times are of this machine and of a script: they
         do not hold the time to read, unless --pause stands for it.

Needs what quickstart.sh needs. No window is opened: the script talks to QEMU's own control
socket, and finds the windows in the log the compositor writes with the option `wmlog`.
"""
import argparse
import json
import pathlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
VERSION = re.search(r"^version=(\S+)", (ROOT / "quickstart.sh").read_text(), re.M)[1]
SCREEN = (1280, 800)
KEYS = {" ": "spc", "-": "minus", ".": "dot", ",": "comma", "/": "slash", ";": "semicolon"}
# Documents: centres from the top left of the window's content, as in e2e_mbos.rs.
FIELD, KIND, VALUE = (587, 456), (707, 456), (851, 456)
TARGET, SET, FIRST_FIELD = (640, 494), (793, 494), (640, 300)


class Failed(Exception):
    pass


class Desktop:
    """A running MBOS: its console, its keyboard, mouse and screen."""

    def __init__(self, command, cwd, out, started, env=None):
        self.out, self.t0, self.log, self.at = out, started, [], 0
        self.times, self.pause, self.actions, self.seen = [], 0, 0, None
        self.tmp = tempfile.mkdtemp(prefix="mbos-")
        path = f"{self.tmp}/qmp"
        self.process = subprocess.Popen(
            command + ["-display", "none", "-append", "wmlog", "-qmp", f"unix:{path},server=on,wait=off"],
            cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()
        while True:
            self.socket = socket.socket(socket.AF_UNIX)
            try:
                self.socket.connect(path)
                break
            except OSError:
                self.socket.close()
                if self.process.poll() is not None:
                    self.reader.join(5)
                    raise Failed("it stopped before the machine started:\n" + "\n".join(self.log[-8:]))
                time.sleep(0.05)
        self.socket.settimeout(60)
        self.answers = self.socket.makefile("r")
        self.answers.readline()
        self.qmp("qmp_capabilities")

    def _read(self):
        for line in self.process.stdout:
            self.log.append(line.decode("utf-8", "replace").rstrip())

    def qmp(self, command, **arguments):
        self.socket.sendall((json.dumps({"execute": command, "arguments": arguments}) + "\n").encode())
        while True:
            line = self.answers.readline()
            if not line:
                raise Failed("QEMU stopped")
            answer = json.loads(line)
            if "return" in answer:
                return answer["return"]
            if "error" in answer:
                raise Failed(f"QEMU: {answer['error'].get('desc')}")

    def wait(self, text, seconds=120):
        """The next line of the console that has `text`."""
        end = time.time() + seconds
        while time.time() < end:
            for i in range(self.at, len(self.log)):
                if text in self.log[i]:
                    self.at = i + 1
                    return self.log[i]
            time.sleep(0.05)
        raise Failed(f"nothing on the console with {text!r} in {seconds} s")

    def wait_all(self, *texts):
        """Lines of different programs, which can come in any order."""
        start, last = self.at, self.at
        for text in texts:
            self.at = start
            self.wait(text)
            last = max(last, self.at)
        self.at = last

    def step(self, name):
        self.times.append((round(time.time() - self.t0, 1), name, self.actions))
        print(f"{self.times[-1][0]:7.1f} s  {self.actions:3} actions  {name}", flush=True)
        time.sleep(1)
        self.qmp("screendump", filename=str(self.out / f"{len(self.times):02}.png"), format="png")
        self.look(name)

    def look(self, name):
        """The console says what a program did; this checks that the screen shows something new."""
        path = pathlib.Path(self.tmp) / "screen.ppm"
        self.qmp("screendump", filename=str(path), format="ppm")
        size = SCREEN[0] * SCREEN[1] * 3
        shown = path.read_bytes()[-size:]
        dots = [shown[i:i + 3] for i in range(0, size, 3 * 7)]
        before, self.seen = self.seen, dots
        if len(set(dots)) < 16:
            raise Failed(f"{name}: the screen is blank")
        changed = sum(a != b for a, b in zip(dots, before)) if before else len(dots)
        if changed * 500 < len(dots):
            raise Failed(f"{name}: the screen shows nothing new")

    def _send(self, *events):
        self.qmp("input-send-event", events=list(events))
        time.sleep(0.02)

    def press(self, *keys, counted=True):
        self.actions += counted
        for down in (True, False):
            for k in keys if down else reversed(keys):
                self._send({"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": k}}})

    def act(self, *keys):
        time.sleep(self.pause)
        self.press(*keys)

    def type(self, text):
        self.actions += 1
        for c in text:
            if c == "_":
                self.press("shift", "minus", counted=False)
            elif c.isupper():
                self.press("shift", c.lower(), counted=False)
            else:
                self.press(KEYS.get(c, c), counted=False)

    def click(self, x, y):
        self.actions += 1
        self._send(*({"type": "abs", "data": {"axis": a, "value": int(v * 0x7FFF / m)}}
                     for a, v, m in (("x", x, SCREEN[0]), ("y", y, SCREEN[1]))))
        for down in (True, False):
            self._send({"type": "btn", "data": {"button": "left", "down": down}})
        time.sleep(0.4)

    def window(self, title):
        """The top left of the content of the window whose title has `title`."""
        for _ in range(40):
            for line in reversed(self.log):
                m = re.search(r'compositor: window \S+ "(.*)" frame .* content (-?\d+),(-?\d+) ', line)
                if m and title in m[1]:
                    return int(m[2]), int(m[3])
            time.sleep(0.25)
        raise Failed(f"no window {title!r}")

    def on(self, spot):
        time.sleep(self.pause)
        x, y = self.window("Documents")
        self.click(x + spot[0], y + spot[1])

    def retype(self, spot, text):
        self.on(spot)
        self.press("ctrl", "a")
        self.press("backspace")
        self.type(text)

    def launch(self, letters, expected):
        self.act("meta_l")
        time.sleep(0.6)
        self.type(letters)
        time.sleep(0.4)
        self.press("ret")
        self.wait(expected)
        time.sleep(1.5)

    def close_window(self):
        self.act("alt", "f4")
        time.sleep(1.2)

    def stop(self):
        try:
            self.qmp("quit")
        except (Failed, OSError, ValueError):
            pass
        try:
            self.process.wait(10)
        except subprocess.TimeoutExpired:
            self.process.kill()
        (self.out / "console.log").write_text("\n".join(self.log) + "\n")
        shutil.rmtree(self.tmp, ignore_errors=True)


def quickstart(d):
    """The steps 1 to 6 of docs/QUICKSTART.md; returns the seconds to the question."""
    d.wait("compositor: ready", 200)
    d.step("1 the desktop is up")
    d.launch("docu", "launched /bin/login")
    d.type("Eva")
    for _ in range(2):
        d.press("tab")
        d.type("eva-password")
    d.press("ret")
    d.wait("login: recovery key shown")
    d.step("2 the recovery key is shown")
    d.act("tab")
    d.press("spc")
    d.wait("objects: impact object 1: 3 affected, 1 pinned not affected")
    d.wait("objects: window shown")
    d.step("3 Documents, Battery capacity: 3 follow it, 1 is pinned")
    d.act("ctrl", "h")
    d.wait("baselines: window shown")
    time.sleep(1)
    d.type("PDR")
    d.press("ret")
    d.wait('baselines: contents of "PDR": 6 objects')
    d.step("4 baseline PDR: 6 documents")
    d.close_window()
    d.on(FIRST_FIELD)
    d.retype(VALUE, "170")
    d.on(SET)
    d.wait("objects: confirm change to object 1: affects 3")
    seconds = time.time() - d.t0
    d.step("5 the question names what the change affects; nothing is saved yet")
    d.act("ret")
    d.wait("objects: set field capacity_wh of object 1 as revision 3")
    d.step("5 saved as revision 3")
    d.act("ctrl", "h")
    d.wait("baselines: window shown")
    time.sleep(1)
    d.act("ctrl", "l")
    d.press("down")
    d.press("ret")
    d.wait('baselines: compared "PDR": 0 added, 0 removed, 1 changed, 2 follow')
    d.press("esc")
    d.step("6 what differs from PDR: 1 changed, 2 whose links moved")
    return seconds


def deeper(d):
    """The part "Put it back" and "See the whole thread"."""
    d.act("ctrl", "r")
    d.wait("baselines: confirm restore of 1: affects 3")
    d.step("restore asks first")
    d.act("ret")
    d.wait("baselines: restored")
    d.step("Battery capacity is 190 again, as revision 4")
    d.close_window()
    d.act("ctrl", "g")
    d.wait("thread: focus 1: 6 boxes")
    d.wait("thread: window shown")
    d.step("Thread: the requirement on the left, the followers on the right")
    d.close_window()


def approval(d, named):  # named: built from this checkout, not the published release
    """The part "Approval": a second person, a document that requires approval, the question."""
    d.launch("peop", "login: people window for Eva")
    d.type("Ada")
    d.press("tab")
    d.type("ada-password")
    d.press("ret")
    d.wait("login: added Ada")
    d.step("a second person, Ada")
    d.close_window()
    if not named:  # v0.5.0-research.1 learns of new persons only when Documents opens
        d.close_window()
        d.launch("docu", "objects: window shown")
    d.act("ctrl", "n")
    d.type("Flight readiness note")
    d.press("ret")
    d.wait('editor: opened object 7 "Flight readiness note"')
    time.sleep(1.5)
    d.close_window()
    d.retype(FIELD, "battery")
    for spot, row, rows in ((KIND, 3, 5), (TARGET, 0, 7)):
        choose(d, spot, row, rows)
    d.on(SET)
    d.wait("objects: set field battery of object 7 as revision 2")
    d.step("a note with a live link to Battery capacity")
    d.act("ctrl", "u")
    time.sleep(1.2)
    for _ in range(3):
        d.press("tab")
    d.press("ret")
    d.wait("with 1001: 1")
    time.sleep(1)
    d.act("ctrl", "p")
    time.sleep(1.2)
    d.press("ret")
    d.wait("objects: approval of object 7 on")
    d.step("the note is shared for editing and requires approval")
    d.act("ctrl", "f")
    d.press("ctrl", "a")
    d.type("inspection drone")
    d.wait("objects: impact object 1: 4 affected, 1 pinned not affected")
    time.sleep(1)
    d.on(FIRST_FIELD)
    d.retype(VALUE, "180")
    d.on(SET)
    if named:
        d.wait("objects: the question names 1 pinned")
        d.wait("objects: the question names 1 that require approval")
    d.wait("objects: confirm change to object 1: affects 4")
    d.step("the question, now with a follower that requires approval")
    d.act("esc")
    time.sleep(1)
    if any("set field capacity_wh of object 1 as revision 5" in l for l in d.log):
        raise Failed("Cancel saved the change")
    d.step("cancelled: nothing was saved")
    d.act("ctrl", "f")
    d.press("ctrl", "a")
    d.type("flight readiness")
    d.wait('objects: search "flight readiness": 1 matches')
    time.sleep(1)
    choose(d, KIND, 0, 5)
    d.retype(FIELD, "status")
    d.retype(VALUE, "ready")
    d.on(SET)
    d.wait("objects: change of object 7 proposed as proposal 1")
    d.step("a change of the note waits for another person")
    log_in(d, "Ada", 1001)
    d.launch("appr", "review: 1 waiting")
    d.act("down")
    d.wait("review: proposal 1 of object 7 by Eva: 1 parts")
    d.step("Ada reads the whole change")
    d.act("ctrl", "ret")
    d.wait("review: proposal 1 of object 7 approved")
    d.wait("review: 0 waiting")
    d.step("Ada approved it")
    d.close_window()
    d.look("Approvals closed")
    d.launch("appr", "review: 2 steps shown")
    d.step("who approved what, and when: proposed by Eva, approved by Ada")
    d.close_window()


def log_in(d, name, principal):
    d.launch("log out", "launched /bin/login")
    d.type(name)
    d.press("tab")
    d.type(f"{name.lower()}-password")
    d.press("ret")
    d.wait(f"compositor: session of {principal} ({name})")
    time.sleep(0.8)


def program(d, other):  # other: somebody else is logged in
    """limit-check, from outside the core (docs/PROGRAMS.md): it finds, a person decides."""
    if other:
        log_in(d, "Eva", 1000)
        d.launch("docu", "objects: window shown")
    for field, value, revision in (("capacity_wh_min", "187.5", 5), ("capacity_wh", "170", 6)):
        d.retype(FIELD, field)
        d.retype(VALUE, value)
        d.on(SET)
        d.wait("objects: confirm change to object 1: affects")
        d.act("ret")
        d.wait(f"objects: set field {field} of object 1 as revision {revision}")
        time.sleep(1)
    d.step("Battery capacity has a minimum, 187.5, and is 170")
    d.launch("grants", "launched /bin/agents")
    d.type("Checker")
    for key in ("tab", "tab", "down", "tab", "spc"):  # the first document, the second program
        d.press(key)
        time.sleep(0.3)
    d.wait_all('agents: 1 "Checker" may work on object 1', "agents: started 1 with limit-check",
               "limit-check: capacity_wh: NOT MET: 170 is below 187.5",
               "limit-check: object 1 revision 6: affects 0, proposal 1")
    d.step("limit-check found it and proposed to write it down")
    d.close_window()
    d.launch("appr", "review: 1 waiting")
    d.act("down")
    d.wait("review: proposal 1 of object 1 by Eva: 1 parts")
    d.step("Eva reads what the program proposes")
    d.act("ctrl", "ret")
    d.wait_all("review: proposal 1 of object 1 approved", "objects: details object 1 revision 7")
    d.close_window()
    d.step("Battery capacity says NOT MET, by a person's decision")


def choose(d, spot, row, rows):
    """Row `row` of a list of `rows`: it opens above its box, 30 px a row."""
    d.on(spot)
    time.sleep(1)
    d.on((spot[0], spot[1] - 40 - 30 * (rows - 1 - row)))
    time.sleep(0.5)


def main():
    p = argparse.ArgumentParser(add_help=False)
    p.add_argument("-h", "--help", action="store_true")
    p.add_argument("--clone")
    p.add_argument("--stage")
    p.add_argument("--files")
    p.add_argument("--program", choices=["limit-check"])
    p.add_argument("--approval", action="store_true")
    p.add_argument("--pause", type=float, default=0)
    p.add_argument("--budget", type=float, default=300)
    p.add_argument("--out", default=str(ROOT / "arm64/.quickstart/walkthrough"))
    a = p.parse_args()
    if a.help:
        print(__doc__.strip())
        return 0
    if sum(map(bool, (a.clone, a.stage, a.files))) > 1:
        p.error("--clone, --stage and --files do not go together")
    out = pathlib.Path(a.out).resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    started, root, d, work, seconds, why = time.time(), ROOT, None, None, None, ""
    try:
        command, env = ["bash", "quickstart.sh", "--fresh"], None
        if a.clone or a.stage or a.files:
            work = pathlib.Path(tempfile.mkdtemp(prefix="mbos-walk-"))
        if a.clone:
            source = str(pathlib.Path(a.clone).resolve()) if pathlib.Path(a.clone).exists() else a.clone
            subprocess.run(["git", "clone", "-q", "--depth", "1", source if "://" in source or "@" in source
                            else f"file://{source}", str(work / "MBOS")], check=True)
            root = work / "MBOS"
            print(f"{time.time() - started:7.1f} s  0 cloned", flush=True)
        elif a.stage:
            built = pathlib.Path(a.stage).resolve() / "target/vibeos/release"
            shutil.copy(built / "kernel.bin", work / "mbos-built-arm64-kernel.bin")
            subprocess.run([sys.executable, str(ROOT / "arm64/seed-image.py"), str(built / "system.img"),
                            str(ROOT / "arm64/se-example"), str(work / "mbos-built-arm64-example.img")], check=True)
            shutil.copy(ROOT / "arm64/release/boot.sh", work)
            command, root = ["bash", "boot.sh", "--example"], work
        elif a.files:  # the data disk goes in `work`, the files stay as they are
            command, root = ["bash", str(pathlib.Path(a.files).resolve() / "boot.sh"), "--example"], work
        d = Desktop(command, root, out, started, env)
        d.pause = a.pause
        seconds = quickstart(d)
        deeper(d)
        if a.approval:
            approval(d, bool(a.stage or a.files))
        if a.program:
            program(d, a.approval)
        if seconds > a.budget:
            why = f"the question came after {seconds:.1f} s; the budget is {a.budget:.0f} s"
    except (Failed, OSError, subprocess.CalledProcessError) as e:
        why = str(e)
        if d:
            try:
                d.step("FAILED here")
            except (Failed, OSError):
                pass
    finally:
        if d:
            d.stop()
        if work:
            shutil.rmtree(work, ignore_errors=True)
    result = {"files": "built" if a.stage or a.files else VERSION, "cloned": bool(a.clone), "pause": a.pause,
              "seconds_to_first_success": seconds and round(seconds, 1), "steps": d.times if d else [],
              "failed": why}
    (out / "times.json").write_text(json.dumps(result, indent=1) + "\n")
    if why:
        print(f"WALKTHROUGH FAIL: {why}\nScreenshots and console: {out}")
        return 1
    print(f"WALKTHROUGH PASS: first success after {seconds:.1f} s (budget {a.budget:.0f} s), "
          f"pause {a.pause:g} s; {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""MBOS model service acceptance on QEMU (TCG, headless), production kernel and modeld.

Boots the staged tree (arm64/stage.sh) several times on one scratch data disk:
  first    authorized/hostile/concurrent/revocation checks (MBOS MODEL FIRST PASS)
  second   reboot: same object, revisions and history (MBOS MODEL SECOND PASS)
  damaged  the host flips one byte in the middle of the journal: modeld refuses every
           request (MBOS MODEL DAMAGED PASS); the original journal is then put back
  hammer   commits revisions until the host SIGKILLs QEMU (a power cut), 3 times, each
           followed by `verify`: every acknowledged revision present and intact, journal
           recovered, volume fsck clean (MBOS MODEL VERIFY PASS)
Serial logs go to target/mbos-evidence/model-*.log. Usage: model-test.py STAGE_DIR
"""
import os, re, signal, subprocess, sys, time

stage = sys.argv[1]
out = os.path.join(stage, "target", "mbos-evidence")
os.makedirs(out, exist_ok=True)
img = os.path.join(out, "model-disk.img")
if os.path.exists(img):
    os.remove(img)
failures = []


def check(ok, what):
    print(("ok   " if ok else "FAIL ") + what, flush=True)
    if not ok:
        failures.append(what)


def xtask(*args):
    return subprocess.run(["cargo", "xtask", *args], cwd=stage, capture_output=True, text=True)


def boot(phase, tag=None, kill_after=None, timeout=900):
    tag = tag or phase
    cmd = ["cargo", "xtask", "run", "--release", "--tcg", "--headless", "--no-net", "--gpu", "none",
           "--disk", img, "--append", f"run=/bin/mbos-test runarg={phase}", "--timeout", str(timeout)]
    lines, committed, killed = [], 0, False
    with open(os.path.join(out, f"model-{tag}.log"), "w") as log:
        p = subprocess.Popen(cmd, cwd=stage, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                             text=True, errors="replace", start_new_session=True)
        for line in p.stdout:
            log.write(line)
            lines.append(line.rstrip("\r\n"))
            m = re.search(r"MBOS COMMITTED (\d+)", line)
            if m:
                committed = int(m.group(1))
                if kill_after and committed >= kill_after:
                    # Land somewhere inside the next append, then cut the power.
                    time.sleep((committed % 5) * 0.05)
                    os.killpg(p.pid, signal.SIGKILL)
                    killed = True
                    break
        p.wait()
    text = "\n".join(lines)
    check("panic" not in text.lower(), f"{tag}: no panic")
    return text, committed, killed


def phase(name):
    text, _, _ = boot(name)
    check(f"MBOS MODEL {name.upper()} PASS" in text, f"{name}: MBOS MODEL {name.upper()} PASS")
    return text


# The built-in guide: two records (create, collection) per file, added on the first start.
guide = len(os.listdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), "mbos/assets/share/mbos/guide")))
text = phase("first")
check("modeld: ready, 0 records" in text, "first boot: empty journal")
check(f"modeld: first start: added {guide} guide documents" in text, f"first boot: {guide} guide documents added")
check("fs: model store opened by pid" in text, "the kernel logged the store's only opener")
check("modeld: restored " in text and "init: /bin/modeld exited with 0, restarting" in text,
      "first boot: a restored backup restarts the service")
check(text.count("init: started /bin/modeld") == 2, "first boot: init started the service twice")
text = phase("second")
want = 2 * guide + 22
check(f"modeld: ready, {want} records" in text, f"second boot: {want} records replayed (guide, 5 revisions, 5 attribute changes, 5 large-document revisions, 4 semantic graph records, 3 governed records)")
check("guide documents" not in text, "second boot: the guide is not added again")

journal = os.path.join(out, "journal.orig")
copied = xtask("disk", "--image", img, "get", "/.model/journal", journal)
check(copied.returncode == 0 and os.path.isfile(journal), "host copy of the journal")
if copied.returncode != 0 or not os.path.isfile(journal):
    print(copied.stderr, file=sys.stderr)
    sys.exit(1)
data = bytearray(open(journal, "rb").read())
bad = os.path.join(out, "journal.damaged")
data[len(data) // 2] ^= 0x20
open(bad, "wb").write(data)
check(xtask("disk", "--image", img, "put", bad, "/.model/journal").returncode == 0, "damaged journal written by the host")
text = phase("damaged")
check("journal damaged at byte" in text, "modeld reported the damage")
check("modeld: restored " in text, "damaged boot: a backup restored over the damage")
check(xtask("disk", "--image", img, "put", journal, "/.model/journal").returncode == 0, "original journal restored")

for i, cut in enumerate([3, 5, 8]):
    _, acked, killed = boot("hammer", f"hammer-{i}", kill_after=cut)
    check(killed and acked >= cut, f"power cut {i} after revision {acked} was acknowledged")
    fsck = xtask("disk", "--image", img, "fsck")
    check(fsck.returncode == 0, f"power cut {i}: volume consistent")
    text, _, _ = boot("verify", f"verify-{i}")
    check("MBOS MODEL VERIFY PASS" in text, f"verify {i}: MBOS MODEL VERIFY PASS")
    m = re.search(r"MBOS RECOVERED REVISION (\d+)", text)
    rec = int(m.group(1)) if m else -1
    check(rec >= acked, f"verify {i}: recovered revision {rec} >= acknowledged {acked}")
    torn = re.search(r"modeld: recovered: dropped (\d+) bytes", text)
    print(f"     cut {i}: {'torn append of ' + torn.group(1) + ' bytes dropped' if torn else 'no torn append'}")

if failures:
    print(f"MBOS MODEL ACCEPTANCE FAIL ({len(failures)})")
    sys.exit(1)
print("MBOS MODEL ACCEPTANCE PASS")

"""Boot twice and verify persistent objects over QEMU serial console."""
import os
import pathlib
import subprocess
import tempfile
import time
import select

ROOT = pathlib.Path(__file__).resolve().parents[1]

def session(disk, commands):
    env = dict(os.environ, MBOS_DISK=str(disk), MBOS_WEB="0", MBOS_SECURE="0")
    p = subprocess.Popen(["bash", "boot/run.sh"], cwd=ROOT, env=env,
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT)
    buffer = b""
    def expect(marker, seconds=120):
        nonlocal buffer
        deadline = time.monotonic() + seconds
        while marker not in buffer:
            if time.monotonic() >= deadline:
                raise RuntimeError(f"Missing {marker!r}: {buffer[-4000:]!r}")
            if select.select([p.stdout], [], [], 1)[0]:
                chunk = os.read(p.stdout.fileno(), 4096)
                if not chunk:
                    raise RuntimeError(f"QEMU exited: {buffer[-4000:]!r}")
                buffer += chunk
                print(chunk.decode(errors="replace"), end="", flush=True)
        buffer = buffer.split(marker, 1)[1]
    try:
        expect(b"MBOS BOOT OK")
        expect(b"# ")
        for command, marker in commands:
            p.stdin.write(command.encode() + b"\n")
            p.stdin.flush()
            expect(marker)
            expect(b"# ")
        p.stdin.write(b"mbos shutdown\n")
        p.stdin.flush()
        if p.wait(timeout=45) != 0:
            raise RuntimeError("QEMU shutdown failed")
    finally:
        if p.poll() is None:
            p.kill()
            p.wait()

with tempfile.TemporaryDirectory() as tmp:
    disk = pathlib.Path(tmp) / "data.img"
    session(disk, [("mbos put proof data 0 '{\"value\":271828}'", b"\r\n1"),
                   ("mbos demo", b"MBOS DEMO OK:"),
                   ("mbos create sample", b"\r\n1"),
                   ("mbos set sample amount 42000", b"\r\n2"),
                   ("mbos document proposal Budget", b"\r\n1"),
                   ("mbos link proposal sample amount", b"\r\n2"),
                   ("mbos resolve proposal", b'"value": 42000'),
                   ("mbos template letter 'Budget: {{sample:amount}}'", b"\r\n1"),
                   ("mbos read letter", b"Budget: 42000"),
                   ("mbos mount", b"MBOS MODELFS OK:"),
                   ("cat /model/letter.md", b"Budget: 42000"),
                   ("mbos set sample amount 43000", b"\r\n3"),
                   ("cat /model/letter.md", b"Budget: 43000"),
                   ("if echo bad > /model/letter.md; then echo BAD; else echo READONLY_OK; fi", b"\r\nREADONLY_OK"),
                   ("mbos unmount", b"MBOS MODELFS UNMOUNTED"),
                   ("mbos backup first", b"MBOS BACKUP OK:"),
                   ("mbos status", b'"schema": 4')])
    session(disk, [("mbos get proof", b"271828"), ("mbos read letter", b"Budget: 43000"), ("mbos resolve proposal", b'"value": 43000'), ("mbos list", b'"id": "sample"'), ("mbos-core /mnt/data/backups/first.db verify", b'"head":')])
print("MBOS BOOT + PERSISTENCE PASS")

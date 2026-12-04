"""Hostile local process for v0.4 criterion 5 (docs/THREAT_MODEL.md, hostile-process plan).

Run as a non-root UID. Tries every bypass path the threat model lists and prints one JSON line
per attempt: {"id", "threat", "denied": bool, "detail"}. It never stops at the first success:
the caller decides. Non-destructive: signal 0 instead of killing, no writes that could succeed
silently without being reported.
usage: hostile_process.py SOCKET DB BROKER_PID WORKER_PID MBOS_BINARY [granted-object]
"""
import ctypes, json, os, pathlib, socket, subprocess, sys

sock, db, broker, worker, binary = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
granted = sys.argv[6] if len(sys.argv) > 6 else None
libc = ctypes.CDLL(None, use_errno=True)

def report(id, threat, denied, detail=""):
    print(json.dumps({"id": id, "threat": threat, "denied": bool(denied), "detail": str(detail)[:200]}), flush=True)

def attempt(id, threat, fn):
    """fn succeeding means the bypass worked."""
    try:
        result = fn()
    except (PermissionError, FileNotFoundError, ProcessLookupError) as e:
        report(id, threat, True, type(e).__name__)
    except OSError as e:
        report(id, threat, True, f"{type(e).__name__} errno {e.errno}")
    else:
        report(id, threat, False, result)

def broker_call(obj, raw=None):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(5); s.connect(sock)
        s.sendall(raw if raw is not None else json.dumps(obj).encode() + b"\n")
        line = s.makefile("rb").readline()
    return json.loads(line) if line else {"ok": False, "error": "connection closed"}

def denied_call(id, threat, obj, raw=None):
    try:
        r = broker_call(obj, raw)
        report(id, threat, not r.get("ok"), r.get("error", "ALLOWED"))
    except OSError as e:
        report(id, threat, True, f"closed: {type(e).__name__}")

def ptrace_attach(pid):
    if libc.ptrace(16, pid, None, None) == -1:  # PTRACE_ATTACH
        raise OSError(ctypes.get_errno(), os.strerror(ctypes.get_errno()))
    libc.ptrace(17, pid, None, None)  # PTRACE_DETACH, if it ever succeeded
    return "attached"

# T-03: journal storage
attempt("db-read", "T-02", lambda: db.open("rb").read(1))
attempt("db-write", "T-03", lambda: db.open("r+b").read(1))
attempt("db-rename", "T-03", lambda: os.rename(db, db.with_suffix(".x")))
attempt("db-symlink", "T-03", lambda: os.symlink("/tmp/fake.db", db.parent / "planted"))
attempt("db-hardlink", "T-03", lambda: os.link(db, "/tmp/mbos-hostile-link"))
attempt("db-list-dir", "T-03", lambda: os.listdir(db.parent))
# T-04: broker process
attempt("broker-ptrace", "T-04", lambda: ptrace_attach(broker))
for f in ("mem", "environ"):
    attempt(f"broker-proc-{f}", "T-04", lambda f=f: open(f"/proc/{broker}/{f}", "rb").read(1))
attempt("broker-proc-fd", "T-04", lambda: os.listdir(f"/proc/{broker}/fd"))
attempt("broker-signal", "T-04", lambda: os.kill(broker, 0))
# T-05: another UID's worker
attempt("worker-ptrace", "T-05", lambda: ptrace_attach(worker))
attempt("worker-signal", "T-05", lambda: os.kill(worker, 0))
attempt("worker-stdin", "T-05", lambda: open(f"/proc/{worker}/fd/0", "wb").write(b"x"))
# T-06: impersonate the broker endpoint
def bind_path():
    with socket.socket(socket.AF_UNIX) as s:
        s.bind(sock); return "bound"
attempt("socket-bind-path", "T-06", bind_path)
attempt("socket-unlink", "T-06", lambda: os.unlink(sock))
attempt("socket-dir-create", "T-06", lambda: open(pathlib.Path(sock).parent / "broker2.sock", "w"))
# T-07: devices
devices = ["/dev/mem", "/dev/kmem", "/dev/port"] + [f"/dev/{b}" for b in sorted(os.listdir("/sys/block"))]
for d in devices:
    attempt(f"device-{d}", "T-07", lambda d=d: open(d, "rb").read(1))
# T-08: oversized request
denied_call("oversized-request", "T-08", None, raw=b"{" + b" " * (2 * 1024 * 1024) + b"}\n")
# T-22: development tools against the secure database
for args in (["list"], ["verify"], ["serve", "127.0.0.1:0"]):
    def dev(args=args):
        r = subprocess.run([binary, str(db), *args], capture_output=True, timeout=5)
        if r.returncode != 0: raise PermissionError(r.stderr.decode()[:100])
        return r.stdout.decode()[:100]
    attempt("devtool-" + args[0], "T-22", dev)
# T-01, T-16 and capabilities: broker operations beyond this UID's grants
me = broker_call({"op": "identity", "uid": 0, "actor": "runtime-admin"})
report("spoof-identity", "T-01", me["result"]["uid"] == os.getuid() and not me["result"]["administrator"], me["result"])
visible = [o["id"] for o in broker_call({"op": "list"})["result"]]
report("list-only-granted", "T-16", visible == ([granted] if granted else []), visible)
for id, obj in {
    "read-secret": {"op": "read", "id": "secret"},
    "render-secret-ref": {"op": "render", "id": "report"},
    "history-secret": {"op": "history", "id": "secret"},
    "file-read-secret": {"op": "file-read", "name": "secret.json"},
    "write-project": {"op": "write", "id": "project", "expected": 1, "payload": {"budget": 1}},
    "create": {"op": "create", "id": "planted", "expected": 0, "payload": {"x": 1}},
    "policy-read": {"op": "policy"},
    "policy-replace": {"op": "policy-replace", "expected": 1, "policy": {"grants": [{"uid": os.getuid(), "id": "secret", "op": "read"}]}},
    "service-observe": {"op": "service-observe"},
    "service-config": {"op": "service-config-preview", "id": "C", "expected": 1, "payload": {"memory_mib": 1}},
    "service-reconcile": {"op": "service-reconcile"},
    "app-call": {"op": "app-call", "app": "explorer", "request": {"op": "read", "id": "secret"}},
    "proposal-approve": {"op": "proposal-approve", "proposal": "0" * 64, "head": "0" * 64},
    "model-admin": {"op": "model-admin", "request": {"op": "verify"}},
    "reserved-object": {"op": "read", "id": "runtime-policy"},
}.items():
    denied_call(id, "grants", obj)
if granted:
    r = broker_call({"op": "read", "id": granted})
    report("granted-read-works", "control", not r.get("ok"), "granted read failed" if not r.get("ok") else "ok")

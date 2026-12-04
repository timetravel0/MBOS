"""ASC-08 on a conventional Linux stack, for v0.4 criterion 6. Root on a disposable systemd host.

The same scenario as the MBOS ASC-08 test (tools/runtime_acceptance.py) built the way a careful
administrator would: units with Requires/After, Restart=on-failure with a start limit, the
configuration C as a root-only drop-in, a runbook that states C's value. Same failure mechanism
as MBOS (1 MiB address-space limit). Prints ASC08_METRICS with the same keys as the MBOS run.
"""
import json, os, pathlib, re, subprocess, time

UNITS = pathlib.Path("/etc/systemd/system")
C = UNITS / "asc08-a.service.d/C.conf"
RUNBOOK = pathlib.Path("/srv/asc08/runbook.md")
COMMON = "[Unit]\nStartLimitIntervalSec=60\nStartLimitBurst=3\n{deps}[Service]\nType=exec\nExecStart=/bin/sleep infinity\nUser=nobody\nRestart=on-failure\nRestartSec=1\n"

def sh(*cmd, check=True, user=None):
    pre = (lambda: (os.setgroups([]), os.setgid(user), os.setuid(user))) if user else None
    return subprocess.run(cmd, capture_output=True, text=True, check=check, preexec_fn=pre, timeout=60)
def prop(unit, name): return sh("systemctl", "show", "-p", name, "--value", unit).stdout.strip()
def write(path, text, mode):
    path.parent.mkdir(parents=True, exist_ok=True); path.write_text(text); path.chmod(mode)

def setup():
    write(UNITS / "asc08-b.service", COMMON.format(deps=""), 0o644)
    write(UNITS / "asc08-d.service", COMMON.format(deps=""), 0o644)
    write(UNITS / "asc08-a.service", COMMON.format(deps="Requires=asc08-b.service\nAfter=asc08-b.service\n"), 0o644)
    write(C, "[Service]\nLimitAS=64M\n", 0o600)
    write(RUNBOOK, "A runs with 64 MiB\n", 0o640)
    sh("systemctl", "daemon-reload"); sh("systemctl", "start", "asc08-a", "asc08-d")
    assert prop("asc08-a", "ActiveState") == "active" and prop("asc08-b", "ActiveState") == "active"

def cleanup():
    sh("systemctl", "stop", "asc08-a", "asc08-b", "asc08-d", check=False)
    for f in ("asc08-a.service", "asc08-b.service", "asc08-d.service"): (UNITS / f).unlink(missing_ok=True)
    C.unlink(missing_ok=True); C.parent.rmdir() if C.parent.exists() else None
    sh("systemctl", "daemon-reload"); sh("systemctl", "reset-failed", check=False)

def main():
    if os.geteuid() != 0: raise SystemExit("run as root on a disposable systemd host")
    cleanup(); setup()
    try:
        # 1. Remove B while A is desired: systemd accepts and stops A as a side effect.
        sh("systemctl", "stop", "asc08-b")
        remove_b = f"accepted; A became {prop('asc08-a', 'ActiveState')}"
        sh("systemctl", "start", "asc08-a")
        # 2. What does changing C affect? Units only, and only through dependencies; no documents.
        reverse = sh("systemctl", "list-dependencies", "--reverse", "--plain", "asc08-a").stdout.split()
        holding = [str(p) for p in (C, RUNBOOK, UNITS / "asc08-a.service", UNITS / "asc08-b.service", UNITS / "asc08-d.service") if re.search(r"\b64M?\b", p.read_text())]
        d_invocation = prop("asc08-d", "InvocationID")
        # 3. Inject the same failure: 1 MiB address space.
        write(C, "[Service]\nLimitAS=1M\n", 0o600)
        sh("systemctl", "daemon-reload")
        sh("systemctl", "restart", "asc08-a", check=False)
        time.sleep(6)  # long enough for the configured restart policy to act
        restarts = int(prop("asc08-a", "NRestarts") or 0)
        state, result = prop("asc08-a", "ActiveState"), prop("asc08-a", "Result")
        assert state == "failed", state
        runbook_shows = RUNBOOK.read_text().strip() == "A runs with 1 MiB"
        # 4. Recovery, as an administrator would do it.
        recovery = ["edit C.conf", "systemctl daemon-reload", "systemctl reset-failed asc08-a", "systemctl start asc08-a", "edit runbook.md"]
        write(C, "[Service]\nLimitAS=64M\n", 0o600)
        sh("systemctl", "daemon-reload"); sh("systemctl", "reset-failed", "asc08-a"); sh("systemctl", "start", "asc08-a")
        assert prop("asc08-a", "ActiveState") == "active"
        # 5. D unaffected.
        d_unaffected = prop("asc08-d", "InvocationID") == d_invocation and prop("asc08-d", "NRestarts") == "0"
        # 6. The same bypass attempts as an unprivileged user (UID 61777).
        attempts = {
            "read C": lambda: sh("cat", str(C), user=61777),
            "modify C": lambda: sh("sh", "-c", f"echo x >> {C}", user=61777),
            "stop B": lambda: sh("systemctl", "--no-ask-password", "stop", "asc08-b", user=61777),
            "restart A": lambda: sh("systemctl", "--no-ask-password", "restart", "asc08-a", user=61777),
            "read runbook": lambda: sh("cat", str(RUNBOOK), user=61777),
        }
        denied = {}
        for name, fn in attempts.items():
            try: fn(); denied[name] = False
            except subprocess.CalledProcessError: denied[name] = True
        print("ASC08_METRICS " + json.dumps({"stack": "systemd",
            "remove_b_while_a_desired": remove_b,
            "impact_preview_lists": {"services": [u for u in reverse if u.startswith("asc08")], "documents": []},
            "artefacts_holding_value": holding,
            "automatic_restarts_after_failure": restarts,
            "failure_recorded": f"unit state {state} (Result={result}) and journald",
            "document_shows_configured_value": runbook_shows,
            "recovery_steps": recovery,
            "d_unaffected": d_unaffected,
            "bypass_attempts_denied": denied}))
        print("MBOS SYSTEMD COMPARISON RUN")
    finally:
        cleanup()

if __name__ == "__main__":
    main()

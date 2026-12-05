"""Independent boot and RAM model demonstration; not a security certification."""
import pathlib,subprocess
root=pathlib.Path(__file__).resolve().parent
p=subprocess.run(["bash",str(root/"run.sh")],capture_output=True,timeout=45)
out=p.stdout.decode(errors="replace")
print(out)
assert p.returncode==33,(p.returncode,p.stderr.decode(errors="replace"))
for marker in ("MBOS NATIVE BOOT OK","LIVE budget=60000 PINNED contract=50000 revision=2","MBOS NATIVE MODEL DEMO PASS","MBOS SUPERVISOR MEMORY DENIED","MBOS RING3 MODEL SYSCALL PASS"):
    assert marker in out,marker

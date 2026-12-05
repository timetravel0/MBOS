"""Independent boot, two user contexts, mailbox and durable budget."""
import os,pathlib,subprocess,tempfile
root=pathlib.Path(__file__).resolve().parent
def boot(disk):
    try:
        p=subprocess.run(["bash",str(root/"run.sh")],capture_output=True,timeout=60,env={**os.environ,"MBOS_NATIVE_DISK":str(disk)})
    except subprocess.TimeoutExpired as e:
        print((e.stdout or b"").decode(errors="replace"),flush=True)
        print((e.stderr or b"").decode(errors="replace"),flush=True)
        raise
    out=p.stdout.decode(errors="replace");print(out,flush=True)
    return p.returncode,out
with tempfile.TemporaryDirectory() as d:
    disk=pathlib.Path(d)/"model.img"
    for i in (1,2):
        code,out=boot(disk)
        assert code==33,code
        for marker in ("MBOS NATIVE BOOT OK",f"MBOS JOURNAL RECOVERED revision={i}", "MBOS SUPERVISOR MEMORY DENIED","MBOS RING3 MODEL SYSCALL PASS","MBOS UNMAPPED STACK DENIED","MBOS HANDLE + MAILBOX + PRIVATE STACK PASS","LIVE budget=60000 PINNED contract=50000 revision=2"):
            assert marker in out,marker
        assert ("MBOS JOURNAL COMMITTED revision=2" in out)==(i==1)
    with disk.open("r+b") as f:
        f.seek(512+16);b=f.read(1);f.seek(512+16);f.write(bytes([b[0]^1]))
    code,out=boot(disk)
    assert code==35 and "MBOS NATIVE PANIC" in out
    print("MBOS NATIVE PERSISTENCE + CORRUPTION DENIAL PASS")

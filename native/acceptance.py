"""Independent boot, two user contexts, mailbox and durable budget."""
import os,pathlib,subprocess,tempfile,time,json
measurements=[]
root=pathlib.Path(__file__).resolve().parent
def boot(disk):
    started=time.monotonic()
    try:
        p=subprocess.run(["bash",str(root/"run.sh")],capture_output=True,timeout=60,env={**os.environ,"MBOS_NATIVE_DISK":str(disk)})
    except subprocess.TimeoutExpired as e:
        print((e.stdout or b"").decode(errors="replace"),flush=True)
        print((e.stderr or b"").decode(errors="replace"),flush=True)
        raise
    measurements.append({"boot_to_exit_ms":round((time.monotonic()-started)*1000),"exit_code":p.returncode})
    out=p.stdout.decode(errors="replace");print(out,flush=True)
    return p.returncode,out
with tempfile.TemporaryDirectory() as d:
    disk=pathlib.Path(d)/"model.img"
    for i in (1,2):
        code,out=boot(disk)
        assert code==33,code
        for marker in ("MBOS NATIVE BOOT OK","MBOS METAMODEL LIVE PINNED IMPACT PASS","MBOS OBJECT id=3 name=contract authority=1",f"MBOS JOURNAL RECOVERED revision={i}", "MBOS SUPERVISOR MEMORY DENIED","MBOS RING3 MODEL SYSCALL PASS","MBOS UNMAPPED STACK DENIED","MBOS HANDLE + MAILBOX + PRIVATE STACK PASS","LIVE budget=60000 PINNED contract=50000 revision=2"):
            assert marker in out,marker
        assert ("MBOS JOURNAL COMMITTED revision=2" in out)==(i==1)
    with disk.open("r+b") as f:
        f.seek(512+16);b=f.read(1);f.seek(512+16);f.write(bytes([b[0]^1]))
    code,out=boot(disk)
    assert code==35 and "MBOS NATIVE PANIC" in out
    print("MBOS NATIVE PERSISTENCE + CORRUPTION DENIAL PASS")

(root/"target"/"metrics-probe-timing.json").write_text(json.dumps(measurements,indent=2)+"\n")

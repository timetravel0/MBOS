"""Secure boot profile acceptance in QEMU; independent disposable disk."""
import os,pathlib,subprocess,tempfile,select,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
def wait(p,marker,seconds=90):
    end=time.monotonic()+seconds;buf=b""
    while time.monotonic()<end:
        if select.select([p.stdout],[],[],0.2)[0]:
            data=os.read(p.stdout.fileno(),4096)
            if not data:break
            buf+=data
            if marker in buf:return buf
    raise AssertionError("Missing "+repr(marker)+": "+buf[-5000:].decode(errors="replace"))
def command(p,line,marker):
    p.stdin.write((line+"\n").encode());p.stdin.flush()
    return wait(p,marker,20)
with tempfile.TemporaryDirectory() as d:
    env={**os.environ,"MBOS_SECURE":"1","MBOS_WEB":"0","MBOS_DISK":str(pathlib.Path(d)/"secure.img")}
    def start():
        p=subprocess.Popen(["bash",str(ROOT/"boot/run.sh")],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,env=env)
        wait(p,b"MBOS SECURE BOOT OK");return p
    p=start()
    try:
        command(p,"mbos runtime '{\"op\":\"create\",\"id\":\"proof\",\"expected\":0,\"payload\":{\"value\":271828}}'",b'"ok": true')
        command(p,"mbos runtime '{\"op\":\"read\",\"id\":\"proof\"}'",b'"value": 271828')
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        p=start()
        command(p,"mbos runtime '{\"op\":\"read\",\"id\":\"proof\"}'",b'"value": 271828')
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        print("MBOS SECURE BOOT + PERSISTENCE PASS")
    finally:
        if p.poll() is None:p.kill();p.wait()

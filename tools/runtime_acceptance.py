"""Linux-only OS isolation acceptance; run as root in disposable CI/VM."""
import json, os, pathlib, socket, subprocess, sys, tempfile
ROOT=pathlib.Path(__file__).resolve().parents[1]
BIN=ROOT/"target/debug/mbos"
def request(path,obj):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(4);s.connect(str(path));s.sendall(json.dumps(obj).encode()+b"\n")
        return json.loads(s.makefile("rb").readline())
def child(path,db,obj):
    out=request(path,obj)
    denied=[]
    for p in (db, pathlib.Path(str(db)+"-wal"),pathlib.Path(str(db)+"-shm")):
        try:
            with p.open("rb") as f:f.read(1)
        except PermissionError:denied.append(True)
        except FileNotFoundError:denied.append(True)
        else:denied.append(False)
    print(json.dumps({"response":out,"raw_denied":all(denied)}))
def as_uid(uid,path,db,obj):
    def demote():
        os.setgroups([]);os.setgid(uid);os.setuid(uid)
    result=subprocess.check_output([sys.executable,str(path.parent/"client.py"),"child",str(path),str(db),json.dumps(obj)],preexec_fn=demote,text=True)
    return json.loads(result)
def main():
    if os.geteuid()!=0:raise SystemExit("Run in isolated Linux CI/VM as root")
    with tempfile.TemporaryDirectory(prefix="mbos-runtime-") as tmp:
        base=pathlib.Path(tmp);base.chmod(0o755)
        (base/"client.py").write_bytes(pathlib.Path(__file__).read_bytes());(base/"client.py").chmod(0o644)
        storage=base/"private";storage.mkdir(mode=0o700)
        db=storage/"truth.db";sock=base/"broker.sock"
        def start():
            proc=subprocess.Popen([str(BIN),str(db),"runtime-serve",str(sock)],stdout=subprocess.PIPE,text=True)
            assert proc.stdout.readline().strip()=="MBOS RUNTIME READY"
            return proc
        proc=start()
        try:
            assert request(sock,{"op":"create","id":"project","expected":0,"payload":{"budget":50000}})["ok"]
            assert not as_uid(61001,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            grants=[{"uid":61001,"id":"project","op":"read"},{"uid":61001,"id":"project","op":"write"}]
            assert request(sock,{"op":"policy-replace","expected":1,"policy":{"grants":grants}})["ok"]
            a=as_uid(61001,sock,db,{"op":"read","id":"project"})
            assert a["response"]["result"]["payload"]["budget"]==50000 and a["raw_denied"]
            b=as_uid(61002,sock,db,{"op":"read","id":"project","uid":61001,"actor":"runtime-admin"})
            assert not b["response"]["ok"] and b["raw_denied"]
            assert not as_uid(61001,sock,db,{"op":"policy-replace","expected":2,"policy":{"grants":[]}})["response"]["ok"]
            assert as_uid(61001,sock,db,{"op":"write","id":"project","expected":1,"payload":{"budget":60000}})["response"]["ok"]
            assert request(sock,{"op":"read","id":"project"})["result"]["payload"]["_runtime_uid"]==61001
            assert not as_uid(61001,sock,db,{"op":"write","id":"project","expected":1,"payload":{"budget":999}})["response"]["ok"]
            assert request(sock,{"op":"policy-replace","expected":2,"policy":{"grants":[]}})["ok"]
            assert not as_uid(61001,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            proc.terminate();proc.wait(timeout=5);sock.unlink()
            proc=start()
            assert not as_uid(61001,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            assert request(sock,{"op":"read","id":"project"})["result"]["payload"]["budget"]==60000
            print("MBOS RUNTIME UID + ISOLATION + REVOCATION PASS")
        finally:
            proc.terminate();proc.wait(timeout=5)
if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1]=="child":child(pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3]),json.loads(sys.argv[4]))
    else:main()

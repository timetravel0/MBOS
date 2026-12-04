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
        binary=base/"mbos";binary.write_bytes(BIN.read_bytes());binary.chmod(0o755)
        storage=base/"private";storage.mkdir(mode=0o700)
        db=storage/"truth.db";sock=base/"broker.sock"
        def start():
            proc=subprocess.Popen([str(binary),str(db),"runtime-serve",str(sock)],stdout=subprocess.PIPE,text=True)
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
            # ADR-0018: the authenticated UID is the journal actor; the payload stays clean.
            assert request(sock,{"op":"read","id":"project"})["result"]["payload"]=={"budget":60000}
            assert request(sock,{"op":"model-admin","request":{"op":"history","id":"project"}})["result"][1]["actor"]=="uid:61001"
            assert not as_uid(61001,sock,db,{"op":"write","id":"project","expected":1,"payload":{"budget":999}})["response"]["ok"]
            assert request(sock,{"op":"policy-replace","expected":2,"policy":{"grants":[]}})["ok"]
            assert not as_uid(61001,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            proc.terminate();proc.wait(timeout=5);sock.unlink()
            proc=start()
            assert not as_uid(61001,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            assert request(sock,{"op":"read","id":"project"})["result"]["payload"]["budget"]==60000
            # Real semantic projection must not disclose a protected reference.
            assert request(sock,{"op":"create","id":"secret","expected":0,"payload":{"value":9000}})["ok"]
            assert request(sock,{"op":"provision","id":"report","kind":"document","expected":0,"payload":{"text":"Budget {{secret:value}}","template":True,"refs":[{"id":"secret","field":"value","rev":None}]}})["ok"]
            assert request(sock,{"op":"policy-replace","expected":3,"policy":{"grants":[{"uid":61001,"id":"report","op":"read"}]}})["ok"]
            assert not as_uid(61001,sock,db,{"op":"render","id":"report"})["response"]["ok"]
            assert request(sock,{"op":"policy-replace","expected":4,"policy":{"grants":[{"uid":61001,"id":"report","op":"read"},{"uid":61001,"id":"secret","op":"read"}]}})["ok"]
            assert as_uid(61001,sock,db,{"op":"render","id":"report"})["response"]["result"]["text"]=="Budget 9000"
            # Proposal authority is separated from execution.
            grants=[{"uid":61001,"id":"project","op":"read"},{"uid":61001,"id":"project","op":"propose"}]
            assert request(sock,{"op":"policy-replace","expected":5,"policy":{"grants":grants}})["ok"]
            proposal=as_uid(61001,sock,db,{"op":"proposal-submit","id":"project","expected":2,"payload":{"budget":70000}})["response"]["result"]["proposal"]
            assert not as_uid(61001,sock,db,{"op":"proposal-approve","proposal":proposal})["response"]["ok"]
            review=request(sock,{"op":"proposal-review","proposal":proposal})["result"]
            assert review["status"]=="pending"
            approved={"op":"proposal-approve","proposal":proposal,"head":review["head"]}
            assert request(sock,approved)["ok"]
            assert request(sock,approved)["result"]["status"]=="committed"
            assert request(sock,{"op":"read","id":"project"})["result"]["payload"]["budget"]==70000
            stale=as_uid(61001,sock,db,{"op":"proposal-submit","id":"project","expected":3,"payload":{"budget":80000}})["response"]["result"]["proposal"]
            review=request(sock,{"op":"proposal-review","proposal":stale})["result"]
            assert request(sock,{"op":"policy-replace","expected":6,"policy":{"grants":[]}})["ok"]
            assert not request(sock,{"op":"proposal-approve","proposal":stale,"head":review["head"]})["ok"]
            # App manifest and runtime share the same authority and policy.
            assert request(sock,{"op":"policy-replace","expected":7,"policy":{"grants":[{"uid":61021,"id":"project","op":"read"},{"uid":61021,"id":"secret","op":"read"}]}})["ok"]
            manifest={"desired":True,"manifest":{"version":"1.0","entry":"model-explorer","uid":61021,"requires":[],"capabilities":[{"resource":"project","operation":"read"}],"limits":{"memory_mib":64,"cpu_seconds":10}}}
            preview=request(sock,{"op":"app-preview","id":"explorer","expected":0,"payload":manifest})["result"]
            assert request(sock,{"op":"app-put","id":"explorer","expected":0,"payload":manifest,"head":preview["head"],"approval":preview["approval"]})["ok"]
            assert as_uid(61021,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            computed=as_uid(61021,sock,db,{"op":"app-call","app":"explorer","request":{"op":"read","id":"project"}})["response"]
            assert computed["ok"] and computed["result"]["isolated_compute"]["bytes"]>0
            assert not as_uid(61021,sock,db,{"op":"app-call","app":"explorer","request":{"op":"read","id":"secret"}})["response"]["ok"]
            assert as_uid(61021,sock,db,{"op":"file-read","name":"project.json"})["response"]["ok"]
            assert not as_uid(61021,sock,db,{"op":"file-read","name":"secret.json"})["response"]["ok"]
            assert not as_uid(61021,sock,db,{"op":"read","id":"secret"})["response"]["ok"]
            assert request(sock,{"op":"policy-replace","expected":8,"policy":{"grants":[]}})["ok"]
            assert not as_uid(61021,sock,db,{"op":"read","id":"project"})["response"]["ok"]
            assert request(sock,{"op":"service-reconcile"})["result"]["explorer"]["observed"]=="denied"
            assert request(sock,{"op":"model-admin","request":{"op":"verify"}})["ok"]
            assert not as_uid(61021,sock,db,{"op":"model-admin","request":{"op":"verify"}})["response"]["ok"]
            assert request(sock,{"op":"policy-replace","expected":9,"policy":{"grants":[{"uid":61001,"id":"report","op":"read"},{"uid":61001,"id":"report","op":"propose"},{"uid":61001,"id":"secret","op":"read"}]}})["ok"]
            dp=as_uid(61001,sock,db,{"op":"proposal-submit","id":"report","expected":1,"text":"Revised {{secret:value}}"})["response"]
            assert dp["ok"]
            ph=dp["result"]["proposal"]
            review=request(sock,{"op":"proposal-review","proposal":ph})["result"]
            assert request(sock,{"op":"proposal-approve","proposal":ph,"head":review["head"]})["ok"]
            assert as_uid(61001,sock,db,{"op":"file-read","name":"report.md"})["response"]["result"]["body"]=="Revised 9000"
            # Dependency-governed actual worker processes.
            def service(id,expected,payload):
                preview=request(sock,{"op":"service-preview","id":id,"expected":expected,"payload":payload})
                if not preview["ok"]:return preview
                return request(sock,{"op":"service-put","id":id,"expected":expected,"payload":payload,"head":preview["result"]["head"],"approval":preview["result"]["approval"]})
            b={"uid":61011,"desired":True,"requires":[]}
            a={"uid":61012,"desired":True,"requires":["B"]}
            d={"uid":61013,"desired":True,"requires":[]}
            for id,payload in (("B",b),("A",a),("D",d)):assert service(id,0,payload)["ok"]
            assert request(sock,{"op":"service-observe"})["result"]["A"]["observed"]=="running"
            assert not service("B",1,{**b,"desired":False})["ok"]
            assert not as_uid(61001,sock,db,{"op":"service-reconcile"})["response"]["ok"]
            assert service("A",1,{**a,"desired":False})["ok"]
            assert service("B",1,{**b,"desired":False})["ok"]
            observed=request(sock,{"op":"service-observe"})["result"]
            assert observed["A"]["observed"]=="stopped" and observed["B"]["observed"]=="stopped" and observed["D"]["observed"]=="running"
            proc.terminate();proc.wait(timeout=5);sock.unlink()
            proc=start()
            observed=request(sock,{"op":"service-observe"})["result"]
            assert observed["A"]["observed"]=="stopped" and observed["D"]["observed"]=="running"
            print("MBOS RUNTIME UID + ISOLATION + REVOCATION PASS")
            print("MBOS SEMANTIC PROJECTION + SERVICE LIFECYCLE PASS")
        finally:
            proc.terminate();proc.wait(timeout=5)
if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1]=="child":child(pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3]),json.loads(sys.argv[4]))
    else:main()

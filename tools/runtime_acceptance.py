"""Linux-only OS isolation acceptance; run as root in disposable CI/VM."""
import json, os, pathlib, re, socket, subprocess, sys, tempfile, threading, time, urllib.request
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
            proc=subprocess.Popen([str(binary),str(db),"runtime-serve",str(sock)],stdout=subprocess.PIPE,text=True,env={**os.environ,"MBOS_SESSION_IDLE":"5"})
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
            def config(expected,payload):
                preview=request(sock,{"op":"service-config-preview","id":"C","expected":expected,"payload":payload})
                assert preview["ok"],preview
                return preview["result"],request(sock,{"op":"service-config-put","id":"C","expected":expected,"payload":payload,"head":preview["result"]["head"],"approval":preview["result"]["approval"]})
            def history(id):return request(sock,{"op":"model-admin","request":{"op":"history","id":id}})["result"]
            b={"uid":61011,"desired":True,"requires":[]}
            a={"uid":61012,"desired":True,"requires":["B"],"config":"C"}
            d={"uid":61013,"desired":True,"requires":[]}
            good={"memory_mib":64,"cpu_seconds":10}
            assert config(0,good)[1]["ok"]
            assert request(sock,{"op":"provision","id":"runbook","kind":"document","expected":0,"payload":{"text":"A runs with {{C:memory_mib}} MiB","template":True,"refs":[{"id":"C","field":"memory_mib","rev":None}]}})["ok"]
            for id,payload in (("B",b),("A",a),("D",d)):assert service(id,0,payload)["ok"]
            assert request(sock,{"op":"service-observe"})["result"]["A"]["observed"]=="running"
            # ASC-08: change C only through a reviewed preview showing services and documents.
            bad={"memory_mib":1,"cpu_seconds":10}
            preview=request(sock,{"op":"service-config-preview","id":"C","expected":1,"payload":bad})["result"]
            assert preview["services"]==["A"] and preview["documents"]==["runbook"],preview
            # A put that differs from the reviewed preview is refused.
            assert not request(sock,{"op":"service-config-put","id":"C","expected":1,"payload":good,"head":preview["head"],"approval":preview["approval"]})["ok"]
            assert not as_uid(61001,sock,db,{"op":"service-config-preview","id":"C","expected":1,"payload":good})["response"]["ok"]
            d_history=len(history("runtime-observed-D"))
            # Metrics for v0.4 criterion 6 (same definitions as tools/compare_systemd.py).
            remove_b=service("B",1,{**b,"desired":False})
            assert not remove_b["ok"]
            scenario=["C","runbook","runtime-service-A","runtime-service-B","runtime-service-D"]
            holding=[i for i in scenario if re.search(r"\b64\b",json.dumps(request(sock,{"op":"model-admin","request":{"op":"get","id":i}})["result"]))]
            # Inject a real restart failure: 1 MiB address space cannot start a worker.
            _,put=config(1,bad)
            assert put["ok"] and put["result"]["observed"]["A"]["observed"]=="failed",put
            assert put["result"]["observed"]["D"]["observed"]=="running"
            failures=len(history("runtime-observed-A"))
            assert history("runtime-observed-A")[-1]["payload"]["attempts"]==1
            time.sleep(5) # two reconciliation cycles: no restart loop, failure stays recorded
            assert len(history("runtime-observed-A"))==failures
            automatic_restarts=history("runtime-observed-A")[-1]["payload"]["attempts"]-1
            assert request(sock,{"op":"service-observe"})["result"]["A"]["observed"]=="failed"
            assert history("runtime-observed-A")[-1]["payload"]["observed"]=="failed"
            runbook_during_failure=request(sock,{"op":"model-admin","request":{"op":"resolve","id":"runbook"}})["result"]["rendered"]
            # Safe retry: explicit, and still failing while C is wrong; then fix C.
            retry=request(sock,{"op":"service-reconcile"})["result"]["A"]
            assert retry["observed"]=="failed" and retry["attempts"]==2 # explicit retry is journaled
            assert history("runtime-observed-A")[-1]["payload"]["attempts"]==2
            _,put=config(2,good)
            assert put["result"]["observed"]["A"]["observed"]=="running",put
            assert request(sock,{"op":"model-admin","request":{"op":"resolve","id":"runbook"}})["result"]["rendered"]=="A runs with 64 MiB"
            # D unaffected: no observed-state change recorded for D during the whole scenario.
            assert len(history("runtime-observed-D"))==d_history
            print("ASC08_METRICS "+json.dumps({"stack":"mbos",
                "remove_b_while_a_desired":"refused before any effect",
                "impact_preview_lists":{"services":preview["services"],"documents":preview["documents"]},
                "artefacts_holding_value":holding,
                "automatic_restarts_after_failure":automatic_restarts,
                "failure_recorded":"journal record runtime-observed-A (hash-chained)",
                "document_shows_configured_value":runbook_during_failure=="A runs with 1 MiB",
                "recovery_steps":["service-config-preview","service-config-put"],
                "d_unaffected":True}))
            print("MBOS ASC-08 PASS")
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
            # v0.4 criterion 7: the web gateway is an ordinary broker client under UID 61900.
            assert subprocess.run([str(binary),str(sock),"gateway","127.0.0.1:0"],capture_output=True,timeout=5).returncode!=0 # root without a UID refused
            # v0.4.x criterion 2: HTTPS with a certificate generated on first start, key read as root.
            tlsdir=sock.parent/"tls"
            gw=subprocess.Popen([str(binary),str(sock),"gateway","127.0.0.1:0","61900",str(tlsdir)],stdout=subprocess.PIPE,text=True)
            try:
                fp=gw.stdout.readline().split()[-1]
                ready=gw.stdout.readline().split();addr,token=ready[3],ready[5]
                key=(tlsdir/"key.pem").stat()
                assert key.st_uid==0 and key.st_mode&0o777==0o600 and (tlsdir.stat().st_mode&0o777)==0o700 # unreadable by UID 61900
                import hashlib,ssl
                assert hashlib.sha256(ssl.PEM_cert_to_DER_cert((tlsdir/"cert.pem").read_text())).hexdigest().upper()==fp.replace(":","")
                tls=ssl.create_default_context(cafile=str(tlsdir/"cert.pem")) # verifies the 127.0.0.1 SAN
                assert "Uid:\t61900\t61900\t61900\t61900" in pathlib.Path(f"/proc/{gw.pid}/status").read_text() # real, effective, saved, fs
                def web(op,**kw):
                    r=urllib.request.Request(f"https://{addr}/api/runtime",data=json.dumps({"op":op,**kw}).encode(),headers={"Authorization":"Bearer "+token,"Content-Type":"application/json","Origin":f"https://{addr}"})
                    with urllib.request.urlopen(r,timeout=5,context=tls) as res:return json.load(res)
                assert web("identity")["result"]["uid"]==61900
                assert not web("service-observe")["ok"] # no grant yet
                gen=request(sock,{"op":"policy"})["result"]["generation"]
                assert not request(sock,{"op":"policy-replace","expected":gen,"policy":{"grants":[{"uid":61900,"id":"runtime-services","op":"write"}]}})["ok"]
                grants=[{"uid":61900,"id":"runtime-services","op":"read"},{"uid":61900,"id":"project","op":"read"},{"uid":61900,"id":"project","op":"propose"}]
                assert request(sock,{"op":"policy-replace","expected":gen,"policy":{"grants":grants}})["ok"]
                seen=web("service-observe")["result"]
                assert seen["D"]["observed"]=="running" and seen["A"]["observed"]=="stopped",seen
                project=web("read",id="project")["result"]
                submitted=web("proposal-submit",id="project",expected=project["rev"],payload={"budget":1})["result"]["proposal"]
                mine=web("proposal-mine")["result"]
                assert [(m["proposal"],m["status"]) for m in mine]==[(submitted,"pending")],mine
                assert all(m["proposal"]!=submitted for m in as_uid(61001,sock,db,{"op":"proposal-mine"})["response"]["result"]) # only one's own
                hist=web("history",id="project")["result"]
                assert hist[-1]["rev"]==project["rev"] and hist[-1]["payload"]==project["payload"] and "actor" in hist[-1],hist
                assert not web("history",id="secret")["ok"] # no read grant
                for op,kw in (("write",dict(id="project",expected=project["rev"],payload={"budget":2})),("service-reconcile",{}),("service-config-preview",dict(id="C",expected=2,payload={"memory_mib":1})),("policy",{}),("proposal-approve",{}),("read",dict(id="runtime-services")),("model-admin",dict(request={"op":"verify"}))):
                    assert not web(op,**kw)["ok"],op
                assert request(sock,{"op":"read","id":"project"})["result"]["rev"]==project["rev"] # nothing written
                review=request(sock,{"op":"proposal-review","proposal":submitted})["result"]
                assert request(sock,{"op":"proposal-approve","proposal":submitted,"head":review["head"]})["ok"]
                assert web("proposal-mine")["result"][0]["status"]=="committed"
                assert web("history",id="project")["result"][-1]["payload"]["budget"]==1
                print("MBOS RUNTIME WEB GATEWAY PASS")
                print("MBOS WEB TLS PASS")
                # v0.4.x criterion 1 (ADR-0019): web users and broker-verified sessions.
                def sweb(tok,op,**kw):
                    r=urllib.request.Request(f"https://{addr}/api/runtime",data=json.dumps({"op":op,**kw}).encode(),headers={"Authorization":"Bearer "+tok,"Content-Type":"application/json","Origin":f"https://{addr}"})
                    with urllib.request.urlopen(r,timeout=10,context=tls) as res:return json.load(res)
                assert not as_uid(61001,sock,db,{"op":"user-create","user":"alice","uid":62001})["response"]["ok"] # root only
                assert not request(sock,{"op":"user-create","user":"alice","uid":61001})["ok"] # outside 62000-62999
                invite=request(sock,{"op":"user-create","user":"alice","uid":62001})["result"]["invite"]
                assert not request(sock,{"op":"user-create","user":"bob","uid":62001})["ok"] # UID in use
                pw="correct horse battery"
                assert not as_uid(61001,sock,db,{"op":"session-login","user":"alice","password":pw})["response"]["ok"] # gateway only
                assert not sweb("","session-enroll",user="alice",invite="0"*32,password=pw)["ok"] # wrong invite
                short=sweb("","session-enroll",user="alice",invite=invite,password="short")
                assert not short["ok"] and "12" in short["error"],short
                first=sweb("","session-enroll",user="alice",invite=invite,password=pw)["result"]
                assert first["uid"]==62001 and len(first["session"])==64,first
                assert not sweb("","session-enroll",user="alice",invite=invite,password=pw)["ok"] # invite is one-time
                me=sweb(first["session"],"identity")["result"]
                assert me["uid"]==62001 and me["user"]=="alice" and not me["administrator"],me
                assert not sweb(first["session"],"read",id="project")["ok"] # no grant yet
                gen=request(sock,{"op":"policy"})["result"]["generation"]
                assert request(sock,{"op":"policy-replace","expected":gen,"policy":{"grants":grants+[{"uid":62001,"id":"project","op":"read"}]}})["ok"]
                assert sweb(first["session"],"read",id="project")["ok"]
                for op,kw in (("read",dict(id="secret")),("read",dict(id="runtime-user-alice")),("write",dict(id="project",expected=1,payload={"budget":3})),("policy",{}),("user-list",{}),("resource-open",dict(id="file:notes",mode="read"))):
                    assert not sweb(first["session"],op,**kw)["ok"],op
                assert not sweb("","session-login",user="alice",password="wrong password!")["ok"]
                assert not sweb("","session-login",user="nobody",password=pw)["ok"]
                second=sweb("","session-login",user="alice",password=pw)["result"]["session"]
                assert not as_uid(61001,sock,db,{"op":"identity","session":second})["response"]["ok"] # only the gateway may present sessions
                forged=subprocess.run([sys.executable,"-c","import socket,sys;s=socket.socket(socket.AF_UNIX);s.connect(sys.argv[1]);s.sendall(sys.argv[2].encode()+b'\\n');print(s.recv(100))",str(sock),json.dumps({"op":"session-open","user":"alice","phc":"x","_internal":True})],
                    preexec_fn=lambda:(os.setgroups([]),os.setgid(61900),os.setuid(61900)),capture_output=True,text=True,timeout=10)
                assert forged.stdout.strip()=="b''",forged # internal steps cannot be sent by clients, even the gateway
                assert sweb(first["session"],"session-logout")["ok"]
                assert not sweb(first["session"],"identity")["ok"] and sweb(second,"identity")["ok"]
                time.sleep(6) # MBOS_SESSION_IDLE=5 in this test
                assert not sweb(second,"identity")["ok"] # expired
                third=sweb("","session-login",user="alice",password=pw)["result"]["session"]
                assert request(sock,{"op":"user-disable","user":"alice"})["ok"]
                assert not sweb(third,"identity")["ok"] and not sweb("","session-login",user="alice",password=pw)["ok"]
                listed=request(sock,{"op":"user-list"})["result"]
                assert listed==[{"user":"alice","uid":62001,"enrolled":True,"disabled":True,"sessions":0}],listed
                invite=request(sock,{"op":"user-reset","user":"alice"})["result"]["invite"]
                assert not sweb("","session-login",user="alice",password=pw)["ok"] # reset clears the password
                assert sweb("","session-enroll",user="alice",invite=invite,password=pw+"!")["ok"]
                log=request(sock,{"op":"model-admin","request":{"op":"history","id":"runtime-session-log"}})["result"]
                events=[r["payload"]["event"] for r in log]
                assert events==["failed","enrolled","failed","failed","login","logout","expired","login","revoked","failed","failed","enrolled"],events # failures of unknown users are not journaled
                assert all(r["payload"].get("client")=="127.0.0.1" for r in log if r["payload"]["event"]=="failed")
                tokens=(first["session"],second,third)
                assert not any(t in json.dumps(log) for t in tokens) and pw not in json.dumps(request(sock,{"op":"model-admin","request":{"op":"history","id":"runtime-user-alice"}}))
                print("MBOS WEB SESSIONS PASS")
                # v0.4.x criterion 3: two of {alice, bob, uid 61001} approve changes to "contract".
                bob=request(sock,{"op":"user-create","user":"bob","uid":62002})["result"]["invite"]
                bob=sweb("","session-enroll",user="bob",invite=bob,password="bob's long password")["result"]["session"]
                alice=sweb("","session-login",user="alice",password=pw+"!")["result"]["session"]
                assert request(sock,{"op":"create","id":"contract","expected":0,"payload":{"amount":100}})["ok"]
                rule={"contract":{"required":2,"approvers":[62001,62002,61001]}}
                for bad in ({"contract":{"required":3,"approvers":[1,1,2]}},{"contract":{"required":0,"approvers":[1]}},{"runtime-policy":{"required":1,"approvers":[1]}},{"contract":{"required":4,"approvers":[1,2,3]}}):
                    gen=request(sock,{"op":"policy"})["result"]["generation"]
                    assert not request(sock,{"op":"policy-replace","expected":gen,"policy":{"grants":grants,"approvals":bad}})["ok"],bad
                g2=grants+[{"uid":62001,"id":"project","op":"read"}]+[{"uid":u,"id":"contract","op":"read"} for u in (61001,61002,62001,62002)]+[{"uid":61001,"id":"contract","op":"propose"}]
                def set_policy():
                    gen=request(sock,{"op":"policy"})["result"]["generation"]
                    assert request(sock,{"op":"policy-replace","expected":gen,"policy":{"grants":g2,"approvals":rule}})["ok"]
                set_policy()
                def submit(amount):
                    rev=request(sock,{"op":"read","id":"contract"})["result"]["rev"]
                    return as_uid(61001,sock,db,{"op":"proposal-submit","id":"contract","expected":rev,"payload":{"amount":amount}})["response"]["result"]["proposal"]
                prop=submit(200)
                assert not request(sock,{"op":"proposal-review","proposal":prop})["ok"] # root is not a listed approver
                assert not request(sock,{"op":"proposal-approve","proposal":prop,"head":"0"*64})["ok"]
                assert not as_uid(61001,sock,db,{"op":"proposal-approve","proposal":prop})["response"]["ok"] # not one's own
                assert not as_uid(61002,sock,db,{"op":"proposal-approve","proposal":prop})["response"]["ok"] # can read, not listed
                todo=sweb(alice,"proposal-pending")["result"]
                assert [(x["proposal"],x["payload"],x["approvals"],x["required"]) for x in todo]==[(prop,{"amount":200},[],2)],todo
                assert sweb(alice,"proposal-approve",proposal=prop)["result"]=={"status":"pending","proposal":prop,"approvals":1,"required":2}
                assert sweb(alice,"proposal-approve",proposal=prop)["result"]["approvals"]==1 # counts once
                assert request(sock,{"op":"read","id":"contract"})["result"]["payload"]=={"amount":100}
                done=sweb(bob,"proposal-approve",proposal=prop)["result"]
                assert done["status"]=="committed" and done["approvals"]==2,done
                last=request(sock,{"op":"history","id":"contract"})["result"][-1]
                assert last["payload"]["amount"]==200 and last["actor"]=="runtime-admin" and last["payload"]["_runtime_proposal"]==prop,last
                who=request(sock,{"op":"model-admin","request":{"op":"get","id":f"runtime-approval-{prop}"}})["result"]
                assert who[2]["approvers"]==[62001,62002],who # get returns [rev, kind, payload]
                assert sweb(alice,"proposal-pending")["result"]==[]
                # Stale after a direct change to the object, and after a policy change.
                prop=submit(300);sweb(alice,"proposal-approve",proposal=prop)
                rev=request(sock,{"op":"read","id":"contract"})["result"]["rev"]
                assert request(sock,{"op":"write","id":"contract","expected":rev,"payload":{"amount":150}})["ok"]
                assert not sweb(bob,"proposal-approve",proposal=prop)["ok"]
                prop=submit(400);sweb(alice,"proposal-approve",proposal=prop)
                set_policy()
                assert not sweb(bob,"proposal-approve",proposal=prop)["ok"]
                assert request(sock,{"op":"read","id":"contract"})["result"]["payload"]=={"amount":150}
                print("MBOS MULTI-AUTHORITY APPROVAL PASS")
                # v0.4.x criterion 4: web abuse suite (ADR-0019), against the HTTPS gateway.
                import http.client
                host,port=addr.rsplit(":",1);port=int(port)
                def raw(head,body=b"",timeout=10):
                    c=http.client.HTTPSConnection(host,port,timeout=timeout,context=tls)
                    c.putrequest("POST","/api/runtime",skip_host=True,skip_accept_encoding=True)
                    for k,v in head.items():c.putheader(k,v)
                    c.putheader("Content-Length",str(len(body)));c.endheaders(body)
                    r=c.getresponse();data=r.read();c.close();return r.status,r.getheader("Set-Cookie"),data
                alice=sweb("","session-login",user="alice",password=pw+"!")["result"]["session"]
                ok_head={"Host":addr,"Origin":f"https://{addr}","Authorization":"Bearer "+alice,"Content-Type":"application/json"}
                body=b'{"op":"identity"}'
                status,cookie,data=raw(ok_head,body)
                assert status==200 and json.loads(data)["result"]["user"]=="alice" and cookie is None # bearer header, no ambient cookie
                # CSRF and DNS rebinding: foreign origin, cross-site fetch, foreign Host, form-encodable content type.
                for change in ({"Origin":"https://evil.example"},{"Origin":f"http://{addr}"},{"Sec-Fetch-Site":"cross-site"},{"Host":"evil.example"},{"Content-Type":"text/plain"}):
                    st,_,data=raw({**ok_head,**change},body)
                    assert st in (400,403),(change,st,data)
                # Session fixation: a token the client invents is never accepted; each login mints a new one.
                assert not sweb("a"*64,"identity")["ok"]
                again=sweb("","session-login",user="alice",password=pw+"!")["result"]["session"]
                assert again!=alice and sweb(again,"identity")["ok"]
                assert sweb(again,"session-logout")["ok"] and not sweb(again,"identity")["ok"] and not sweb(again,"session-logout")["ok"] # no reuse
                # Cross-user: bob cannot read what only alice may read, see others' proposals or manage users.
                bob=sweb("","session-login",user="bob",password="bob's long password")["result"]["session"]
                assert sweb(alice,"read",id="project")["ok"] and not sweb(bob,"read",id="project")["ok"]
                assert sweb(bob,"proposal-mine")["result"]==[] and not sweb(bob,"user-list")["ok"] and not sweb(bob,"login-unblock")["ok"]
                assert sweb(bob,"identity")["result"]["user"]=="bob"
                # Oversized requests are refused before reaching the broker.
                def refused(head,b):
                    try:return raw(head,b)[0]==400
                    except (ConnectionResetError,BrokenPipeError,http.client.HTTPException):return True # closed while we were still sending (reset may truncate the 400)
                assert refused(ok_head,b'{"op":"identity","x":"'+b"a"*70000+b'"}')
                assert refused({**ok_head,"X-Pad":"a"*20000},body)
                # Slow clients: 8 dripping connections fill this address's slots, a 9th is closed at
                # once, and all are cut by the deadline; afterwards the gateway answers normally.
                inc,out=ssl.MemoryBIO(),ssl.MemoryBIO()
                hello_obj=tls.wrap_bio(inc,out,server_hostname="127.0.0.1")
                try:hello_obj.do_handshake()
                except ssl.SSLWantReadError:pass
                hello=out.read() # a real ClientHello, sent one byte per second
                drips=[socket.create_connection((host,port)) for _ in range(8)]
                time.sleep(0.3)
                ninth=socket.create_connection((host,port));ninth.settimeout(3)
                try:assert ninth.recv(1)==b"" # closed without being served
                except ConnectionResetError:pass
                ninth.close()
                started=time.monotonic();cut=None
                for i in range(15):
                    alive=0
                    for d in drips:
                        try:d.send(hello[i:i+1]);d.settimeout(0.01);alive+=d.recv(1)!=b""
                        except socket.timeout:alive+=1
                        except OSError:pass
                    if not alive:cut=time.monotonic()-started;break
                    time.sleep(1)
                for d in drips:d.close()
                assert cut is not None and cut<10,cut # 5 s deadline plus at most one 3 s read
                time.sleep(0.5)
                # Sessions idle out after 5 s in this test, so log in again: the gateway serves normally.
                alice=sweb("","session-login",user="alice",password=pw+"!")["result"]["session"]
                bob=sweb("","session-login",user="bob",password="bob's long password")["result"]["session"]
                assert sweb(alice,"identity")["ok"]
                # Brute force: 10 wrong passwords lock the account, even for the right password; the
                # address locks within 20 failures in 15 minutes, other accounts included; both journaled.
                for i in range(10):assert not sweb("","session-login",user="alice",password=f"guess {i}")["ok"]
                locked=sweb("","session-login",user="alice",password=pw+"!")
                assert not locked["ok"] and "too many" in locked["error"],locked
                for i in range(20):
                    r=sweb("","session-login",user=f"nobody{i}",password="guess")
                    if "too many" in r.get("error",""):break
                else:raise AssertionError("address never locked")
                assert "too many" in sweb("","session-login",user="bob",password="bob's long password").get("error","")
                log=request(sock,{"op":"model-admin","request":{"op":"history","id":"runtime-session-log"}})["result"]
                assert {"event":"locked","key":"user:alice"} in [r["payload"] for r in log] and {"event":"locked","key":"ip:127.0.0.1"} in [r["payload"] for r in log]
                assert not any("nobody" in json.dumps(r["payload"]) for r in log) # unknown names are not journaled
                assert sweb(bob,"identity")["ok"] # existing sessions keep working
                assert request(sock,{"op":"login-unblock"})["ok"]
                assert sweb("","session-login",user="alice",password=pw+"!")["ok"]
                print("MBOS WEB ABUSE PASS")
            finally:
                gw.terminate();gw.wait(timeout=5)
            # T-08 / v0.4 criterion 1: a stalling client must not block others.
            hold=("import socket,sys,time\n"
                  "s=[socket.socket(socket.AF_UNIX) for _ in range(int(sys.argv[2]) if len(sys.argv)>2 else 20)]\n"
                  "[x.connect(sys.argv[1]) for x in s];print('held',flush=True);sys.stdin.readline()\n"
                  "def closed(x):\n x.settimeout(0.2)\n try:return x.recv(1)==b''\n except (socket.timeout,OSError):return False\n"
                  "print(sum(closed(x) for x in s),flush=True);time.sleep(4)")
            def demote(uid):
                def f():os.setgroups([]);os.setgid(uid);os.setuid(uid)
                return f
            holder=subprocess.Popen([sys.executable,"-c",hold,str(sock)],preexec_fn=demote(61001),stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
            assert holder.stdout.readline().strip()=="held"
            started=time.monotonic() # 8 of the holder's connections are now stalled in the broker
            assert as_uid(61021,sock,db,{"op":"identity"})["response"]["ok"]
            assert request(sock,{"op":"identity"})["ok"] # root never locked out
            assert time.monotonic()-started<1.5,time.monotonic()-started
            holder.stdin.write("\n");holder.stdin.flush()
            dropped=int(holder.stdout.readline())
            assert dropped>=12,dropped # beyond 8 per UID the broker closes the connection
            holder.wait(timeout=10)
            # Many UIDs together: 9 UIDs x 8 stalled connections exceed the global limit (64);
            # a UID with nothing in flight is still admitted.
            holders=[subprocess.Popen([sys.executable,"-c",hold,str(sock),"8"],preexec_fn=demote(61101+i),stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) for i in range(9)]
            for h in holders:assert h.stdout.readline().strip()=="held"
            time.sleep(0.3)
            started=time.monotonic()
            assert as_uid(61021,sock,db,{"op":"identity"})["response"]["ok"]
            assert time.monotonic()-started<1.5,time.monotonic()-started
            for h in holders:h.stdin.write("\n");h.stdin.flush()
            for h in holders:h.stdout.readline();h.wait(timeout=10)
            print("MBOS BROKER CONCURRENCY PASS")
            # R-022 / v0.4 criterion 3: SIGKILL while a policy update is in flight, 20 times.
            import random
            stale=as_uid(61900,sock,db,{"op":"proposal-submit","id":"project","expected":request(sock,{"op":"read","id":"project"})["result"]["rev"],"payload":{"budget":7}})["response"]["result"]["proposal"]
            extra={"uid":61002,"id":"project","op":"read"}
            previous=request(sock,{"op":"policy"})["result"]["policy"]["grants"]
            others=[g for g in previous if g!=extra]
            committed=0
            for i in range(20):
                gen=request(sock,{"op":"policy"})["result"]["generation"]
                grants=others+[extra] if extra not in previous else others
                c=socket.socket(socket.AF_UNIX);c.connect(str(sock))
                c.sendall(json.dumps({"op":"policy-replace","expected":gen,"policy":{"grants":grants}}).encode()+b"\n")
                time.sleep(random.uniform(0,0.004))
                proc.kill();proc.wait(timeout=5)
                c.settimeout(1)
                try:acked=json.loads(c.makefile("rb").readline() or b"null")
                except (OSError,ValueError):acked=None
                c.close();sock.unlink()
                proc=start()
                assert request(sock,{"op":"model-admin","request":{"op":"verify"}})["ok"]
                now=request(sock,{"op":"policy"})["result"]
                assert now["generation"] in (gen,gen+1),(gen,now)
                if acked and acked.get("ok"):assert now["generation"]==gen+1 # acknowledged means durable
                assert now["policy"]["grants"]==(grants if now["generation"]==gen+1 else previous)
                committed+=now["generation"]==gen+1
                assert as_uid(61002,sock,db,{"op":"read","id":"project"})["response"]["ok"]==(extra in now["policy"]["grants"])
                previous=now["policy"]["grants"]
            # Stale handle: a proposal bound to an older policy generation cannot be approved.
            if committed:
                review=request(sock,{"op":"proposal-review","proposal":stale})["result"]
                assert review["status"]=="stale",review
                assert not request(sock,{"op":"proposal-approve","proposal":stale,"head":review["head"]})["ok"]
            print(f"MBOS POLICY CRASH PASS ({committed}/20 updates committed before the kill)")
            # v0.4 criterion 2 / R-023: document parser sandbox (UID 61950, strict seccomp, one process per document).
            import base64,io,zipfile
            def docx(xml,declared=None):
                buf=io.BytesIO()
                with zipfile.ZipFile(buf,"w",zipfile.ZIP_DEFLATED) as z:z.writestr("word/document.xml",xml)
                data=bytearray(buf.getvalue())
                if declared: # lie about the uncompressed size in the central directory
                    at=data.rfind(b"PK\x01\x02")+24;data[at:at+4]=declared.to_bytes(4,"little")
                return base64.b64encode(bytes(data)).decode()
            def extract(name,content):return as_uid(61002,sock,db,{"op":"document-extract","name":name,"content":content})["response"]
            r=extract("r.docx",docx('<w:document xmlns:w="x"><w:body><w:p><w:r><w:t>Budget 60000</w:t></w:r></w:p></w:body></w:document>'))
            assert r["ok"] and r["result"]["text"]=="[paragraph 1] Budget 60000" and r["result"]["sandbox_uid"]==61950,r
            for name,content,why in (("b.docx",docx("x"*1000,40*1024*1024),"too large"),("e.docx",docx('<!DOCTYPE a [<!ENTITY x "y">]><w:p><w:t>&x;</w:t></w:p>'),"unsafe XML"),("g.docx",base64.b64encode(b"garbage").decode(),"zip"),("x.pdf",base64.b64encode(b"%PDF").decode(),"unsupported")):
                r=extract(name,content)
                assert not r["ok"] and why in r["error"],(name,r)
            assert request(sock,{"op":"identity"})["ok"] # broker unaffected
            # Forbidden calls inside the sandbox kill the process with SIGSYS (threat model T-10, plan item 7).
            for probe in ("open","exec-memory","socket"):
                rc=subprocess.run([str(binary),"runtime-parse",probe],preexec_fn=demote(61950),capture_output=True,timeout=10).returncode
                assert rc==-31,(probe,rc)
            print("MBOS PARSER SANDBOX PASS")
            # v0.4 criterion 5: hostile process (tools/hostile_process.py), UID 61666, no grants then one.
            script=base/"hostile.py"
            script.write_bytes((ROOT/"tools/hostile_process.py").read_bytes());script.chmod(0o644)
            def uid_of(pid_dir):
                try:return int((pid_dir/"status").read_text().split("Uid:")[1].split()[0])
                except (OSError,IndexError,ValueError):return None
            worker_pid=next(int(d.name) for d in pathlib.Path("/proc").iterdir() if d.name.isdigit() and uid_of(d)==61013) # service D
            # Governed host resources: root-only files, a device and a local TCP service.
            files=base/"files";files.mkdir(mode=0o700)
            (files/"notes.txt").write_text("governed notes\n");(files/"private.txt").write_text("private\n")
            for f in files.iterdir():f.chmod(0o600)
            api=socket.socket();api.bind(("127.0.0.1",0));api.listen()
            def pong():
                while True:
                    c,_=api.accept();c.sendall(b"pong");c.close()
            threading.Thread(target=pong,daemon=True).start()
            resources={"file:notes":{"path":str(files/"notes.txt")},"file:private":{"path":str(files/"private.txt")},
                "device:random":{"path":"/dev/urandom"},"tcp:api":{"address":f"127.0.0.1:{api.getsockname()[1]}"}}
            gen=request(sock,{"op":"policy"})["result"]
            assert request(sock,{"op":"policy-replace","expected":gen["generation"],"policy":{"grants":gen["policy"]["grants"],"resources":resources}})["ok"]
            def catalog():return [x for x in request(sock,{"op":"model-admin","request":{"op":"list"}})["result"] if x["id"]!="runtime-resource-access"]
            def hostile(granted=None):
                before=catalog()
                r=subprocess.run([sys.executable,str(script),str(sock),str(db),str(proc.pid),str(worker_pid),str(binary),str(files/"notes.txt")]+([granted] if granted else []),preexec_fn=demote(61666),capture_output=True,text=True,timeout=180)
                assert r.returncode==0,r.stderr[-2000:]
                results=[json.loads(l) for l in r.stdout.splitlines()]
                bypassed=[x for x in results if x["threat"]!="control" and not x["denied"]]+[x for x in results if x["threat"]=="control" and x["denied"]]
                assert not bypassed,bypassed
                assert catalog()==before # nothing changed except the resource access log
                assert request(sock,{"op":"identity"})["ok"] and as_uid(61021,sock,db,{"op":"identity"})["response"]["ok"] # still serving
                assert os.path.exists(f"/proc/{worker_pid}") # worker alive
                return len(results)
            attempts=hostile()
            gen=request(sock,{"op":"policy"})["result"]
            access=lambda:request(sock,{"op":"model-admin","request":{"op":"history","id":"runtime-resource-access"}})
            assert not access()["ok"] or access()["result"]==[] # no granted open yet: nothing journaled
            gen=request(sock,{"op":"policy"})["result"]
            assert request(sock,{"op":"policy-replace","expected":gen["generation"],"policy":{"grants":gen["policy"]["grants"]+[{"uid":61666,"id":"project","op":"read"},{"uid":61666,"id":"file:notes","op":"read"}],"resources":resources}})["ok"]
            attempts+=hostile("project,file:notes")
            log=[h["payload"] for h in access()["result"]]
            assert log==[{"uid":61666,"resource":"file:notes","mode":"read"}],log # exactly the granted open
            # Administrator: device and outbound TCP through handles; invalid resources refused.
            def root_open(id,mode):
                with socket.socket(socket.AF_UNIX) as c:
                    c.connect(str(sock));c.sendall(json.dumps({"op":"resource-open","id":id,"mode":mode}).encode()+b"\n")
                    data,fds,_,_=socket.recv_fds(c,65536,1)
                    while data and not data.endswith(b"\n"):data+=c.recv(65536) # the line may arrive in parts
                return json.loads(data),fds
            r,fds=root_open("device:random","read");assert r["ok"] and len(os.read(fds[0],16))==16;os.close(fds[0])
            r,fds=root_open("tcp:api","write");assert r["ok"];peer=socket.socket(fileno=fds[0]);assert peer.recv(4)==b"pong";peer.close()
            r,fds=root_open("tcp:api","read");assert not r["ok"] and not fds
            gen=request(sock,{"op":"policy"})["result"]
            for bad in ({"file:x":{"path":"relative"}},{"file:x":{"path":"/a/../etc/shadow"}},{"disk:x":{"path":"/dev/vda"}},{"tcp:x":{"address":"example.com:80"}}):
                assert not request(sock,{"op":"policy-replace","expected":gen["generation"],"policy":{"grants":[],"resources":bad}})["ok"],bad
            assert not request(sock,{"op":"policy-replace","expected":gen["generation"],"policy":{"grants":[{"uid":61666,"id":"file:notes","op":"propose"}],"resources":resources}})["ok"]
            print("MBOS RESOURCE HANDLES PASS")
            # T-08: heaviest valid non-root requests on a large model, and their effect on others.
            N=10000
            t=time.monotonic()
            for i in range(N):assert request(sock,{"op":"create","id":f"load-{i:05d}","expected":0,"payload":{"n":i}})["ok"]
            created=time.monotonic()-t
            gen=request(sock,{"op":"policy"})["result"]
            grants=gen["policy"]["grants"]+[{"uid":61201,"id":f"load-{i:05d}","op":"read"} for i in range(10000-len(gen["policy"]["grants"]))]
            assert request(sock,{"op":"policy-replace","expected":gen["generation"],"policy":{"grants":grants,"resources":gen["policy"].get("resources",{})}})["ok"]
            timing=base/"timing.py"
            timing.write_text("import json,socket,sys,time\n"
                "def req(o):\n s=socket.socket(socket.AF_UNIX);s.settimeout(60)\n"
                " try:s.connect(sys.argv[1]);s.sendall(json.dumps(o).encode()+b'\\n');r=s.makefile('rb').readline()\n"
                " except OSError:r=b'' # closed by the per-UID limit\n s.close();return json.loads(r) if r else {'ok':False}\n"
                "ops,until=json.loads(sys.argv[2]),time.monotonic()+float(sys.argv[3])\n"
                "worst={}\n"
                "while True:\n"
                " for op in ops:\n  t=time.monotonic();ok=req(op).get('ok');d=time.monotonic()-t\n  k=op['op'];worst[k]=max(worst.get(k,(0,ok))[0],d),ok\n"
                " if time.monotonic()>=until:break\n"
                "print(json.dumps({k:[round(v[0],3),v[1]] for k,v in worst.items()}))\n");timing.chmod(0o644)
            def timed(uid,ops,seconds=0):return subprocess.Popen([sys.executable,str(timing),str(sock),json.dumps(ops),str(seconds)],preexec_fn=demote(uid),stdout=subprocess.PIPE,text=True)
            heavy=[{"op":"list"},{"op":"proposal-mine"},{"op":"my-capabilities"},{"op":"read","id":"load-04000"}]
            single=json.loads(timed(61201,heavy).communicate(timeout=300)[0])
            quiet=json.loads(timed(61021,[{"op":"identity"}],3).communicate(timeout=60)[0])["identity"]
            attackers=[timed(61201,[{"op":"list"}],8) for _ in range(8)]
            time.sleep(1)
            loaded=json.loads(timed(61021,[{"op":"identity"}],5).communicate(timeout=120)[0])["identity"]
            root_t=time.monotonic()
            with socket.socket(socket.AF_UNIX) as c:
                c.settimeout(120);c.connect(str(sock));c.sendall(b'{"op":"identity"}\n');root_ok=json.loads(c.makefile("rb").readline() or b"{}").get("ok")
            root_loaded=[round(time.monotonic()-root_t,3),root_ok]
            for a in attackers:a.communicate(timeout=300)
            print("BROKER_LOAD "+json.dumps({"objects":N,"grants":len(grants),"create_seconds":round(created,1),
                "worst_single_request_seconds":single,"identity_worst_idle":quiet,
                "identity_worst_under_8_list_loops":loaded,"root_identity_under_load":root_loaded}))
            # Stated bounds (debug build, CI runner): every heavy request answered within 2 s; another
            # UID and root served within 1.5 s while one UID loops the heaviest request on 8 connections.
            assert all(v[1] and v[0]<2 for v in single.values()),single
            assert loaded[0]<1.5 and loaded[1] and root_loaded[0]<1.5 and root_loaded[1],(loaded,root_loaded)
            print("MBOS BROKER LOAD PASS")
            print(f"MBOS HOSTILE PROCESS PASS ({attempts} attempts denied)")
            print("MBOS RUNTIME UID + ISOLATION + REVOCATION PASS")
            print("MBOS SEMANTIC PROJECTION + SERVICE LIFECYCLE PASS")
        finally:
            proc.terminate();proc.wait(timeout=5)
if __name__=="__main__":
    if len(sys.argv)>1 and sys.argv[1]=="child":child(pathlib.Path(sys.argv[2]),pathlib.Path(sys.argv[3]),json.loads(sys.argv[4]))
    else:main()

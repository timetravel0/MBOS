"""Exercise the actual guest API through loopback-only QEMU forwarding."""
import hashlib, json, os, pathlib, re, select, socket, subprocess, tempfile, time, urllib.error, urllib.request
ROOT=pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1",0)); port=sock.getsockname()[1]
    env=dict(os.environ,MBOS_WEB="1",MBOS_SECURE="0",MBOS_WEB_PORT=str(port),MBOS_DISK=str(pathlib.Path(tmp)/"disk.img"))
    p=subprocess.Popen(["bash","boot/run.sh"],cwd=ROOT,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
    buf=b""
    try:
        deadline=time.monotonic()+120
        while time.monotonic()<deadline:
            if select.select([p.stdout],[],[],1)[0]:
                data=os.read(p.stdout.fileno(),4096)
                if not data: raise RuntimeError("Guest exited")
                buf+=data
                # Never print the temporary credential.
                m=re.search(rb"MBOS WEB READY \S+ TOKEN ([0-9a-f]{64})",buf)
                a=re.search(rb"MBOS AGENT TOKEN ([0-9a-f]{64})",buf)
                if m and a and b"MBOS BOOT OK" in buf: break
        else: raise RuntimeError("Web guest did not become ready")
        token=m.group(1).decode()
        agent=a.group(1).decode()
        url=f"http://127.0.0.1:{port}"
        with urllib.request.urlopen(url,timeout=10) as r:
            assert b"Model Workspace" in r.read()
        def call(op,_token=None,**kwargs):
            body=json.dumps(dict(op=op,**kwargs)).encode()
            r=urllib.request.Request(url+"/api/model",data=body,headers={"Authorization":"Bearer "+(_token or token),"Content-Type":"application/json","Origin":url})
            with urllib.request.urlopen(r,timeout=10) as res: return json.load(res)
        assert call("put",id="budget",kind="data",expected=0,payload={"amount":50})==1
        assert call("template",id="report",expected=0,text="Budget {{budget:amount}}")==1
        assert call("resolve",id="report")["rendered"]=="Budget 50"
        assert call("put",id="budget",kind="data",expected=1,payload={"amount":60})==2
        assert call("resolve",id="report")["rendered"]=="Budget 60"
        assert call("verify")["records"]==3
        # Semantic operations inside the guest (v0.3 RC): context, reviewed import, live render, impact, trace.
        assert call("semantic-context")["contract"]=="mbos.semantic.v1"
        source="Budget report"
        plan={"contract":"mbos.semantic.v1","head":call("verify")["head"],"source":source,"source_hash":hashlib.sha256(source.encode()).hexdigest(),"planner":"guest-smoke","unresolved":[],"document_id":"imported","document_expected":0,"template":"Budget report: {{budget:amount}}","operations":[]}
        preview=call("import-preview",plan=plan)
        assert preview["status"]=="preview"
        # The agent token may preview but never commit or write.
        for op,kw in (("import-commit",dict(plan=plan,approval=preview["plan_hash"])),("put",dict(id="budget",kind="data",expected=2,payload={"amount":1}))):
            try: call(op,_token=agent,**kw); raise AssertionError("agent token wrote: "+op)
            except urllib.error.HTTPError as e: assert b"read/preview only" in e.read()
        assert call("import-commit",plan=plan,approval=preview["plan_hash"])["status"]=="committed"
        assert call("resolve",id="imported")["rendered"]=="Budget report: 60"
        assert "imported" in call("impact",id="budget")
        assert call("trace",id="imported")["nodes"]
        assert call("get",id="budget")[0]==2
        print("MBOS WEB GUEST SEMANTIC PASS")
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush()
        assert p.wait(timeout=45)==0
        print("MBOS WEB GUEST PASS")
    finally:
        if p.poll() is None: p.kill();p.wait()

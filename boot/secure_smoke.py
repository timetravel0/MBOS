"""Secure boot profile acceptance in QEMU; independent disposable disk."""
import hashlib,http.client,json,os,pathlib,re,socket,ssl,subprocess,tempfile,select,time,urllib.error,urllib.request
ROOT=pathlib.Path(__file__).resolve().parents[1]
def wait(p,marker,seconds=90):
    end=time.monotonic()+seconds;buf=b""
    while time.monotonic()<end:
        if select.select([p.stdout],[],[],0.2)[0]:
            data=os.read(p.stdout.fileno(),4096)
            if not data:break
            buf+=data
            if re.search(marker,buf):return buf
    raise AssertionError("Missing "+repr(marker)+": "+buf[-5000:].decode(errors="replace"))
def command(p,line,marker):
    p.stdin.write((line+"\n").encode());p.stdin.flush()
    return wait(p,marker,20)
with tempfile.TemporaryDirectory() as d:
    env={**os.environ,"MBOS_SECURE":"1","MBOS_WEB":"0","MBOS_DISK":str(pathlib.Path(d)/"secure.img")}
    def start(e=env,marker=b"MBOS SECURE BOOT OK"):
        p=subprocess.Popen(["bash",str(ROOT/"boot/run.sh")],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,env=e)
        return p,wait(p,marker)
    p,_=start()
    try:
        command(p,"mbos runtime '{\"op\":\"create\",\"id\":\"proof\",\"expected\":0,\"payload\":{\"value\":271828}}'",b'"ok": true')
        command(p,"mbos runtime '{\"op\":\"read\",\"id\":\"proof\"}'",b'"value": 271828')
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        p,_=start()
        command(p,"mbos runtime '{\"op\":\"read\",\"id\":\"proof\"}'",b'"value": 271828')
        # Parser sandbox in the guest (musl build): one sandboxed process per document.
        import base64,io,zipfile
        buf=io.BytesIO()
        with zipfile.ZipFile(buf,"w",zipfile.ZIP_DEFLATED) as z:z.writestr("word/document.xml",'<w:document xmlns:w="x"><w:body><w:p><w:r><w:t>Guest 42</w:t></w:r></w:p></w:body></w:document>')
        doc=base64.b64encode(buf.getvalue()).decode()
        command(p,"mbos runtime '{\"op\":\"document-extract\",\"name\":\"g.docx\",\"content\":\"%s\"}'"%doc,rb'"sandbox_uid": 61950')
        print("MBOS SECURE PARSER SANDBOX PASS")
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        print("MBOS SECURE BOOT + PERSISTENCE PASS")
        # Runtime web gateway in the guest (v0.4 criterion 7), reached from host loopback only.
        with socket.socket() as t:t.bind(("127.0.0.1",0));port=t.getsockname()[1]
        token=rb"MBOS WEB READY \S+ TOKEN ([0-9a-f]{64})"
        p,buf=start({**env,"MBOS_WEB":"1","MBOS_WEB_PORT":str(port)},rb"MBOS SECURE BOOT OK[\s\S]*"+token+rb"|"+token+rb"[\s\S]*MBOS SECURE BOOT OK")
        secret=re.search(token,buf).group(1).decode()  # never printed
        url=f"https://127.0.0.1:{port}"
        # Trust on first use: the served certificate must match the fingerprint on the console.
        fp=re.search(rb"MBOS WEB TLS SHA256 ([0-9A-F:]{95})",buf).group(1).decode()
        pem=ssl.get_server_certificate(("127.0.0.1",port))
        assert hashlib.sha256(ssl.PEM_cert_to_DER_cert(pem)).hexdigest().upper()==fp.replace(":",""),fp
        cafile=pathlib.Path(d)/"gateway.pem";cafile.write_text(pem)
        tls=ssl.create_default_context(cafile=str(cafile))
        def web(op,**kw):
            r=urllib.request.Request(url+"/api/runtime",data=json.dumps({"op":op,**kw}).encode(),headers={"Authorization":"Bearer "+secret,"Content-Type":"application/json","Origin":url})
            with urllib.request.urlopen(r,timeout=10,context=tls) as res:return json.load(res)
        with urllib.request.urlopen(url,timeout=10,context=tls) as r:assert b"MBOS Runtime" in r.read()
        try:urllib.request.urlopen(f"http://127.0.0.1:{port}",timeout=5)
        except (OSError,http.client.HTTPException):pass
        else:raise AssertionError("plain HTTP served")
        assert web("identity")["result"]["uid"]==61900
        assert not web("read",id="proof")["ok"]
        gen=int(re.search(rb'"generation": (\d+)',command(p,"mbos runtime '{\"op\":\"policy\"}'",rb'"generation": \d+')).group(1))
        command(p,"mbos runtime '{\"op\":\"policy-replace\",\"expected\":%d,\"policy\":{\"grants\":[{\"uid\":61900,\"id\":\"proof\",\"op\":\"read\"},{\"uid\":61900,\"id\":\"runtime-services\",\"op\":\"read\"}]}}'"%gen,b'"ok": true')
        assert web("read",id="proof")["result"]["payload"]=={"value":271828}
        assert web("service-observe")["ok"]
        assert web("history",id="proof")["result"][0]["payload"]=={"value":271828}
        assert web("proposal-mine")["result"]==[]
        assert not web("write",id="proof",expected=1,payload={"value":1})["ok"]
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        print("MBOS SECURE WEB GATEWAY PASS")
        # v0.4.x criterion 5: LAN gate. Reached through this machine's non-loopback address; a
        # fresh disk so the generated certificate names that address. Sessions only.
        with socket.socket(socket.AF_INET,socket.SOCK_DGRAM) as u:u.connect(("192.0.2.1",9));lan=u.getsockname()[0] # no packet sent
        assert not lan.startswith("127."),lan
        with socket.socket() as t:t.bind(("127.0.0.1",0));port=t.getsockname()[1]
        ready=rb"MBOS WEB READY \S+ LAN (\S+) SESSIONS ONLY"
        p,buf=start({**env,"MBOS_WEB":"1","MBOS_WEB_PORT":str(port),"MBOS_LAN":"1","MBOS_LAN_HOST":lan,"MBOS_DISK":str(pathlib.Path(d)/"lan.img")},rb"MBOS SECURE BOOT OK[\s\S]*"+ready+rb"|"+ready+rb"[\s\S]*MBOS SECURE BOOT OK")
        assert re.search(ready,buf).group(1).decode()==lan and b"TOKEN" not in buf
        fp=re.search(rb"MBOS WEB TLS SHA256 ([0-9A-F:]{95})",buf).group(1).decode()
        pem=ssl.get_server_certificate((lan,port))
        assert hashlib.sha256(ssl.PEM_cert_to_DER_cert(pem)).hexdigest().upper()==fp.replace(":",""),fp
        cafile=pathlib.Path(d)/"lan.pem";cafile.write_text(pem)
        tls=ssl.create_default_context(cafile=str(cafile)) # verifies the certificate names the LAN address
        url=f"https://{lan}:{port}"
        def lanweb(bearer,op,**kw):
            r=urllib.request.Request(url+"/api/runtime",data=json.dumps({"op":op,**kw}).encode(),headers={"Authorization":"Bearer "+bearer,"Content-Type":"application/json","Origin":url})
            with urllib.request.urlopen(r,timeout=20,context=tls) as res:return json.load(res)
        assert not lanweb("","identity")["ok"] and not lanweb("0"*64,"identity")["ok"] # no console token on the network
        invite=re.search(rb'"invite": "([0-9a-f]{32})"',command(p,"mbos runtime '{\"op\":\"user-create\",\"user\":\"alice\",\"uid\":62001}'",rb'"invite": "[0-9a-f]{32}"')).group(1).decode()
        session=lanweb("","session-enroll",user="alice",invite=invite,password="a long LAN password")["result"]["session"]
        me=lanweb(session,"identity")["result"]
        assert me["uid"]==62001 and me["user"]=="alice",me
        assert lanweb(session,"session-logout")["ok"] and not lanweb(session,"identity")["ok"]
        p.stdin.write(b"mbos shutdown\n");p.stdin.flush();p.wait(timeout=30)
        print("MBOS SECURE LAN GATE PASS")
    finally:
        if p.poll() is None:p.kill();p.wait()

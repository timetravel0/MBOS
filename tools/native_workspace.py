"""Local native-app console clients. Linux kernel authenticates actual UID."""
import argparse,json,socket
APPS={
"model-explorer":{"list","read","semantic-read"},
"document-studio":{"render","provision"},
"system-manager":{"service-preview","service-put","service-observe","service-reconcile","app-list","app-preview","app-put"},
"security-center":{"policy","policy-replace"},
"ai-control-center":{"proposal-submit","proposal-review","proposal-approve"},
}
p=argparse.ArgumentParser()
p.add_argument("socket");p.add_argument("application",choices=APPS)
p.add_argument("request",help="JSON operation")
a=p.parse_args()
r=json.loads(a.request)
if r.get("op") not in APPS[a.application]:p.error("operation not part of this application")
body=json.dumps(r).encode()+b"\n"
if len(body)>65536:p.error("request too large")
with socket.socket(socket.AF_UNIX) as s:
    s.settimeout(10);s.connect(a.socket);s.sendall(body)
    raw=s.makefile("rb").readline(2*1024*1024+1)
if len(raw)>2*1024*1024:raise SystemExit("response too large")
result=json.loads(raw)
print(json.dumps(result,indent=2))
if not result["ok"]:raise SystemExit(1)

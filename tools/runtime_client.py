"""Local Unix socket client; kernel supplies UID, never send a claimed identity."""
import argparse,json,socket
p=argparse.ArgumentParser();p.add_argument("socket");p.add_argument("request",help="JSON operation");a=p.parse_args()
with socket.socket(socket.AF_UNIX) as s:
    s.settimeout(5);s.connect(a.socket);s.sendall(json.dumps(json.loads(a.request)).encode()+b"\n")
    print(json.dumps(json.loads(s.makefile("rb").readline()),indent=2))

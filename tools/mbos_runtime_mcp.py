"""MCP bridge using kernel-authenticated Unix IPC; no admin or approval tools."""
import argparse,json,os,socket,sys
import mbos_mcp
TOOLS={
"read":("Read an explicitly granted current scalar resource.",{"id":{"type":"string"}}),
"semantic_read":("Read a granted ontology or typed object; hidden relation endpoints deny access.",{"id":{"type":"string"}}),
"render":("Render a granted document with every reference authorized.",{"id":{"type":"string"}}),
"propose":("Submit a scalar change proposal; never executes or approves.",{"id":{"type":"string"},"expected":{"type":"integer"},"payload":{"type":"object"}}),
}
def catalog():
    return [{"name":"mbos_"+n,"description":d,"inputSchema":{"type":"object","properties":p,"required":list(p),"additionalProperties":False},"annotations":{"readOnlyHint":n!="propose","destructiveHint":False,"openWorldHint":False}} for n,(d,p) in TOOLS.items()]
class Bridge:
    def __init__(self,path):
        self.path=path
    def call(self,name,args):
        n=name.removeprefix("mbos_")
        if n not in TOOLS or set(args)!=set(TOOLS[n][1]):raise ValueError("denied")
        op={"semantic_read":"semantic-read","propose":"proposal-submit"}.get(n,n)
        body=json.dumps({"op":op,**args}).encode()+b"\n"
        if len(body)>65536:raise ValueError("request too large")
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(4);s.connect(self.path);s.sendall(body)
            raw=s.makefile("rb").readline(2*1024*1024+1)
        if len(raw)>2*1024*1024:raise ValueError("response too large")
        result=json.loads(raw)
        if not result["ok"]:raise ValueError("denied")
        return result["result"]
def main():
    p=argparse.ArgumentParser();p.add_argument("socket");p.add_argument("--allow-context",action="store_true");a=p.parse_args()
    if os.geteuid()==0 or not a.allow_context:sys.exit("Run under dedicated non-root UID and explicitly permit context sharing")
    bridge=Bridge(a.socket)
    mbos_mcp.catalog=catalog
    while True:
        line=sys.stdin.buffer.readline(2*1024*1024+1)
        if not line:break
        if len(line)>2*1024*1024:sys.exit("oversized message")
        try:
            result=mbos_mcp.process(json.loads(line),bridge)
        except (ValueError,UnicodeError):result={"jsonrpc":"2.0","id":None,"error":{"code":-32700,"message":"Parse error"}}
        if result is not None:print(json.dumps(result,ensure_ascii=False),flush=True)
if __name__=="__main__":main()

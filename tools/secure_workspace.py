"""Local graphical MBOS client; no HTTP, direct UID-authenticated broker IPC.
Run from an existing authenticated non-root Linux desktop session.
"""
import argparse,json,os,socket,tkinter as tk
from tkinter import ttk,messagebox
MAX=2*1024*1024
def call(path,op,**args):
    raw=json.dumps({"op":op,**args},ensure_ascii=False).encode()+b"\n"
    if len(raw)>65536:raise ValueError("Request exceeds limit")
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(8);s.connect(path);s.sendall(raw)
        response=s.makefile("rb").readline(MAX+1)
    if len(response)>MAX:raise ValueError("Response exceeds limit")
    r=json.loads(response)
    if not r["ok"]:raise PermissionError("Denied by MBOS")
    return r["result"]
def main():
    p=argparse.ArgumentParser();p.add_argument("socket");a=p.parse_args()
    if os.geteuid()==0:raise SystemExit("Never run graphical Workspace as root")
    root=tk.Tk();root.title("MBOS • Secure Workspace");root.geometry("1000x650")
    style=ttk.Style(root);style.theme_use("clam")
    style.configure(".",font=("TkDefaultFont",11))
    status=tk.StringVar(value="Connecting")
    ttk.Label(root,text="MBOS  /  Secure Workspace",font=("TkDefaultFont",20,"bold")).pack(anchor="w",padx=20,pady=(20,4))
    ttk.Label(root,textvariable=status).pack(anchor="w",padx=20,pady=(0,12))
    tabs=ttk.Notebook(root);tabs.pack(fill="both",expand=True,padx=16,pady=8)
    def action(fn):
        try:fn();status.set("Authorized by Reference Monitor")
        except Exception as e:status.set(str(e));messagebox.showerror("MBOS",str(e),parent=root)
    def panel(title):
        frame=ttk.Frame(tabs,padding=12);tabs.add(frame,text=title)
        return frame
    def output(frame):
        t=tk.Text(frame,wrap="word",height=14);t.pack(fill="both",expand=True,pady=8)
        return t
    def show(t,value):
        t.delete("1.0","end");t.insert("1.0",value if isinstance(value,str) else json.dumps(value,ensure_ascii=False,indent=2))
    def entry(frame,label):
        ttk.Label(frame,text=label).pack(anchor="w");v=ttk.Entry(frame);v.pack(fill="x",pady=4);return v
    explorer=panel("Model Explorer");rid=entry(explorer,"Object ID");out=output(explorer)
    ttk.Button(explorer,text="List permitted objects",command=lambda:action(lambda:show(out,call(a.socket,"list")))).pack(side="left")
    ttk.Button(explorer,text="Read data",command=lambda:action(lambda:show(out,call(a.socket,"read",id=rid.get())))).pack(side="left")
    ttk.Button(explorer,text="Read typed object",command=lambda:action(lambda:show(out,call(a.socket,"semantic-read",id=rid.get())))).pack(side="left")
    docs=panel("Document Studio");did=entry(docs,"Document ID");rev=entry(docs,"Expected revision");body=output(docs)
    def propose_doc():
        result=call(a.socket,"proposal-submit",id=did.get(),expected=int(rev.get()),text=body.get("1.0","end-1c"))
        messagebox.showinfo("Pending approval",result["proposal"],parent=root)
    ttk.Button(docs,text="Render authorized document",command=lambda:action(lambda:show(body,call(a.socket,"render",id=did.get())["text"]))).pack(side="left")
    ttk.Button(docs,text="Submit template proposal",command=lambda:action(propose_doc)).pack(side="left")
    system=panel("System Manager");app=entry(system,"Installed application ID");obj=entry(system,"Resource ID");res=output(system)
    ttk.Button(system,text="Run isolated read computation",command=lambda:action(lambda:show(res,call(a.socket,"app-call",app=app.get(),request={"op":"read","id":obj.get()})))).pack()
    security=panel("Security Center");sec=output(security)
    ttk.Button(security,text="My identity and capabilities",command=lambda:action(lambda:show(sec,{"identity":call(a.socket,"identity"),"capabilities":call(a.socket,"my-capabilities")}))).pack()
    ai=panel("AI Control Center");aid=entry(ai,"Target object ID");arev=entry(ai,"Expected revision");proposal=output(ai)
    def submit():
        r=call(a.socket,"proposal-submit",id=aid.get(),expected=int(arev.get()),payload=json.loads(proposal.get("1.0","end-1c")))
        messagebox.showinfo("Pending administrator review",r["proposal"],parent=root)
    ttk.Button(ai,text="Submit scalar proposal",command=lambda:action(submit)).pack()
    ttk.Label(ai,text="Connect Codex / Claude via the separate UID MCP bridge. No credentials in this UI.").pack(anchor="w",pady=8)
    action(lambda:show(sec,call(a.socket,"identity")))
    root.mainloop()
if __name__=="__main__":main()

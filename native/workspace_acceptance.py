"""Interactive workspace acceptance through QEMU keyboard, serial, and screen."""
import json,os,pathlib,socket,subprocess,tempfile,time,struct,zlib
root=pathlib.Path(__file__).resolve().parent
measurements=[]
evidence=root/"target"/"ui-evidence"
evidence.mkdir(parents=True,exist_ok=True)

def png_from_ppm(raw):
    magic,dimensions,depth,pixels=raw.split(b'\n',3)
    assert magic==b'P6' and depth==b'255'
    width,height=map(int,dimensions.split())
    assert len(pixels)==width*height*3
    def chunk(kind,data):
        return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
    stride=width*3
    scanlines=b''.join(b'\0'+pixels[i:i+stride] for i in range(0,len(pixels),stride))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',width,height,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(scanlines))+chunk(b'IEND',b'')

def session(base,disk,rev,value,edit):
    serial=base/"serial.log";qmp=base/"qmp.sock";qmp.unlink(missing_ok=True)
    with serial.open("wb") as log:
        started=time.monotonic()
        p=subprocess.Popen(["bash",str(root/"run.sh"),"workspace"],stdout=log,stderr=subprocess.STDOUT,env={**os.environ,"MBOS_NATIVE_DISK":str(disk),"MBOS_NATIVE_DISPLAY":"none","MBOS_NATIVE_QMP":str(qmp)})
        def wait(marker):
            end=time.monotonic()+30
            while time.monotonic()<end:
                s=serial.read_text(errors="replace")
                if marker in s:return
                if p.poll() is not None:break
                time.sleep(.05)
            raise AssertionError(marker+"\n"+serial.read_text(errors="replace"))
        try:
            wait(f"MBOS WORKSPACE READY revision={rev} live={value} pinned=50000")
            measurement={"revision":rev,"boot_to_ready_ms":round((time.monotonic()-started)*1000)}
            measurements.append(measurement)
            with socket.socket(socket.AF_UNIX) as sock:
                sock.settimeout(5);sock.connect(str(qmp));io=sock.makefile("rwb")
                json.loads(io.readline())
                def cmd(name,args=None):
                    msg={"execute":name}
                    if args is not None:msg["arguments"]=args
                    io.write(json.dumps(msg).encode()+b"\n");io.flush()
                    while True:
                        res=json.loads(io.readline())
                        if "error" in res:raise AssertionError(res)
                        if "return" in res:return res["return"]
                cmd("qmp_capabilities")
                def key(k):
                    cmd("human-monitor-command",{"command-line":"sendkey "+k})
                    time.sleep(.2)
                shot=base/f"workspace-{rev}.ppm"
                def capture(name):
                    # Wait for the desktop to finish rendering after an input.
                    # Two identical frames avoid saving a partially drawn screen.
                    previous=None
                    for _ in range(12):
                        cmd("screendump",{"filename":str(shot)})
                        raw=shot.read_bytes()
                        if raw==previous:break
                        previous=raw;time.sleep(.08)
                    (evidence/f"r{rev}-{name}.png").write_bytes(png_from_ppm(raw))
                    return raw
                raw=capture("01-desktop")
                assert raw.startswith(b"P6\n640 480\n255\n"),raw[:80]
                assert len(raw)==len(b"P6\n640 480\n255\n")+640*480*3
                # Nonblank framebuffer; serial/keyboard assertions verify behavior.
                assert len(set(raw[100:]))>2
                key("tab");wait(f"MBOS APP EXIT report live={value} write_denied")
                log_text=serial.read_text(errors="replace")
                markers=["MBOS APP START report principal=2","MBOS APP PREEMPT report slice=1","MBOS APP RESUME report","MBOS APP YIELD report",f"MBOS APP EXIT report live={value} write_denied"]
                assert [log_text.index(m) for m in markers]==sorted(log_text.index(m) for m in markers)
                assert "MBOS APP BUDGET EXHAUSTED" not in log_text
                assert capture("02-live-view")!=raw
                key("tab");capture("03-pinned-view");key("h");key("equal");capture("04-history");key("tab")
                if edit:
                    # Pointer starts at 320,240. Move in bounded relative steps.
                    pos=[320,240]
                    def move(x,y):
                        while pos!=[x,y]:
                            dx=max(-60,min(60,x-pos[0]));dy=max(-60,min(60,y-pos[1]))
                            cmd("input-send-event",{"events":[{"type":"rel","data":{"axis":"x","value":dx}},{"type":"rel","data":{"axis":"y","value":dy}}]})
                            pos[0]+=dx;pos[1]+=dy;time.sleep(.12)
                    def button(down):
                        cmd("input-send-event",{"events":[{"type":"btn","data":{"down":down,"button":"left"}}]});time.sleep(.2)
                    def click(x,y):move(x,y);button(True);button(False)
                    # Select report from object window then budget.
                    click(80,154);wait("MBOS MOUSE VIEW 1")
                    click(80,120);wait("MBOS MOUSE VIEW 0")
                    # Maximize and restore inspector with the titlebar control.
                    click(590,76);wait("MBOS WINDOW MAXIMIZE id=1");capture("05-maximized")
                    click(600,62);wait("MBOS WINDOW UNMAXIMIZE id=1")
                    # Enlarge inspector vertically by 20 pixels, then shrink back.
                    move(623,415);button(True);move(623,435);button(False)
                    wait("MBOS WINDOW RESIZE id=1 w=430 h=374");capture("06-resized")
                    move(623,435);button(True);move(623,415);button(False)
                    wait("MBOS WINDOW RESIZE id=1 w=430 h=354")
                    # Drag inspector title 18px left, 16px down.
                    move(300,76);button(True);move(282,92);button(False)
                    wait("MBOS WINDOW MOVE id=1 x=180 y=82");capture("07-moved")
                    # Close inspector, then restore it from taskbar.
                    click(598,92);wait("MBOS WINDOW CLOSE id=1");capture("08-closed")
                    click(240,468);wait("MBOS WINDOW RESTORE id=1");capture("09-restored")
                    # Actual mouse + and commit before preview (must deny).
                    click(270,410);wait("MBOS MOUSE ACTION 1")
                    click(470,410);wait("MBOS MOUSE ACTION 4")
                    wait("MBOS WORKSPACE COMMIT DENIED");capture("10-denied")
                    # Review and commit continue with the existing keyboard oracle.
                    key("p");wait("MBOS WORKSPACE PREVIEW base=1 draft=51000");capture("11-review")
                    # Change invalidates the reviewed value.
                    key("equal");key("ret")
                    end=time.monotonic()+5
                    while serial.read_text(errors="replace").count("MBOS WORKSPACE COMMIT DENIED")<2 and time.monotonic()<end:time.sleep(.05)
                    assert serial.read_text(errors="replace").count("MBOS WORKSPACE COMMIT DENIED")==2
                    key("p");wait("MBOS WORKSPACE PREVIEW base=1 draft=52000")
                    key("esc");key("equal");key("p")
                    wait("MBOS WORKSPACE PREVIEW base=1 draft=51000")
                    click(470,410);wait("MBOS WORKSPACE COMMITTED revision=2 live=51000 pinned=50000");capture("12-committed")
                    click(410,323)
                    for k in ("7","2","5","0","1","backspace","0","ret"):key(k)
                    wait("MBOS WORKSPACE DRAFT INPUT 72500");capture("13-direct-input")
                    click(365,410);wait("MBOS WORKSPACE PREVIEW base=2 draft=72500")
                    started_commit=time.monotonic()
                    click(470,410);wait("MBOS WORKSPACE COMMITTED revision=3 live=72500 pinned=50000");capture("14-second-commit")
                    measurement["mouse_to_commit_observed_ms"]=round((time.monotonic()-started_commit)*1000)
                if edit:
                    # Prepare but do not approve a change; exiting must not commit.
                    click(410,323)
                    for k in ("9","9","9","9","9","9","9","9","9","9","ret"):key(k)
                    wait("MBOS WORKSPACE DRAFT INPUT 999999999")
                    click(365,410);wait("MBOS WORKSPACE PREVIEW base=3 draft=999999999");capture("15-abandoned-preview")
                key("h");key("equal");key("q");wait("MBOS WORKSPACE EXIT")
            assert p.wait(timeout=10)==33
        except Exception:
            # Reconnect rather than relying on a possibly closed QMP stream.
            if p.poll() is None and qmp.exists():
                try:
                    with socket.socket(socket.AF_UNIX) as rescue:
                        rescue.settimeout(3);rescue.connect(str(qmp))
                        stream=rescue.makefile("rwb");json.loads(stream.readline())
                        for request in ({"execute":"qmp_capabilities"},{"execute":"screendump","arguments":{"filename":str(base/"failed.ppm")}}):
                            stream.write(json.dumps(request).encode()+b"\n");stream.flush()
                            while True:
                                response=json.loads(stream.readline())
                                if "error" in response:raise RuntimeError(response)
                                if "return" in response:break
                        (evidence/f"r{rev}-failure.png").write_bytes(png_from_ppm((base/"failed.ppm").read_bytes()))
                except Exception as e:print("Failure screenshot unavailable:",e)
            raise
        finally:
            if p.poll() is None:p.kill();p.wait()
            (evidence/f"r{rev}-serial.log").write_bytes(serial.read_bytes())
            print(serial.read_text(errors="replace"))
with tempfile.TemporaryDirectory() as d:
    base=pathlib.Path(d);disk=base/"workspace.img"
    session(base,disk,1,50000,True)
    before=disk.read_bytes()
    for index,value in enumerate((50000,51000,72500)):
        record=before[index*512:(index+1)*512]
        assert struct.unpack_from("<8sQQQQ",record)==(b"MBOSN001",index+1,value,50000,0 if index==0 else 1)
        assert not any(record[40:508])
        assert zlib.crc32(record[:508])==struct.unpack_from("<I",record,508)[0]
    assert not any(before[1536:]),"unexpected commit after denial/abandoned draft"
    print("SCENARIO exact_commits_and_abandoned_preview PASS")
    session(base,disk,3,72500,False)
    assert disk.read_bytes()==before,"read-only navigation changed journal"
    print("SCENARIO read_only_reboot_no_mutation PASS")
print("MBOS NATIVE WORKSPACE KEYBOARD + REVIEW + PERSISTENCE PASS")

(root/"target"/"metrics-workspace-timing.json").write_text(json.dumps(measurements,indent=2)+"\n")

"""Independent boot, two user contexts, mailbox and durable budget."""
import os,pathlib,subprocess,tempfile,time,json,struct,zlib
measurements=[]
root=pathlib.Path(__file__).resolve().parent
def boot(disk):
    started=time.monotonic()
    try:
        p=subprocess.run(["bash",str(root/"run.sh")],capture_output=True,timeout=60,env={**os.environ,"MBOS_NATIVE_DISK":str(disk)})
    except subprocess.TimeoutExpired as e:
        print((e.stdout or b"").decode(errors="replace"),flush=True)
        print((e.stderr or b"").decode(errors="replace"),flush=True)
        raise
    measurements.append({"boot_to_exit_ms":round((time.monotonic()-started)*1000),"exit_code":p.returncode})
    out=p.stdout.decode(errors="replace");print(out,flush=True)
    return p.returncode,out
with tempfile.TemporaryDirectory() as d:
    disk=pathlib.Path(d)/"model.img"
    for i in (1,2):
        code,out=boot(disk)
        assert code==33,code
        for marker in ("MBOS NATIVE BOOT OK","MBOS METAMODEL LIVE PINNED IMPACT PASS",f"MBOS JOURNAL RECOVERED revision={i}", "MBOS SUPERVISOR MEMORY DENIED","MBOS RING3 MODEL SYSCALL PASS","MBOS UNMAPPED STACK DENIED","MBOS HANDLE + MAILBOX + PRIVATE STACK PASS","LIVE budget=60000 PINNED contract=50000 revision=2"):
            assert marker in out,marker
        assert ("MBOS JOURNAL COMMITTED revision=2" in out)==(i==1)
    original=disk.read_bytes()
    def record(rev,value,initial=50000,actor=1):
        b=bytearray(512)
        struct.pack_into("<8sQQQQ",b,0,b"MBOSN001",rev,value,initial,actor)
        struct.pack_into("<I",b,508,zlib.crc32(b[:508]))
        return bytes(b)
    expected=record(1,50000,actor=0)+record(2,60000)
    assert original[:1024]==expected
    assert not any(original[1024:])
    print("SCENARIO persisted_bytes_and_crc PASS")
    def rejected(name,offset,payload):
        trial=pathlib.Path(d)/(name+".img")
        data=bytearray(original)
        data[offset:offset+len(payload)]=payload
        trial.write_bytes(data)
        code,out=boot(trial)
        assert code==35 and "MBOS NATIVE PANIC" in out,name
        assert trial.read_bytes()==data,name+" modified rejected disk"
        print("SCENARIO "+name+" PASS")
    rejected("crc_corruption",528,bytes([original[528]^1]))
    rejected("wrong_actor_valid_crc",512,record(2,60000,actor=2))
    rejected("wrong_revision_valid_crc",512,record(3,60000))
    rejected("wrong_initial_valid_crc",512,record(2,60000,initial=60000))
    rejected("out_of_range_valid_crc",512,record(2,1_000_000_000))
    rejected("gap_before_record",512,bytes(512)+record(3,60000))
    reserved=bytearray(record(2,60000));reserved[40]=1
    struct.pack_into("<I",reserved,508,zlib.crc32(reserved[:508]))
    rejected("reserved_field_valid_crc",512,reserved)
    rejected("torn_record",512,record(2,60000)[:24]+bytes(488))
    assert disk.read_bytes()==original
    print("MBOS NATIVE PERSISTENCE + CORRUPTION DENIAL PASS")

(root/"target"/"metrics-probe-timing.json").write_text(json.dumps(measurements,indent=2)+"\n")

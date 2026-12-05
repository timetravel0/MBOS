"""Native footprint guard. Standard library only; compare same-toolchain builds."""
import argparse,json,pathlib,struct,subprocess

ROOT=pathlib.Path(__file__).resolve().parent.parent
LIMIT={"kernel_bytes":256*1024,"load_bytes":1024*1024,"iso_bytes":16*1024*1024,"external_packages":0}
PROFILES=("probe","workspace")

def sources(root):
    files=subprocess.check_output(["git","-C",str(root),"ls-files","native/src","src/capability.rs"],text=True).splitlines()
    groups={}
    for name in files:
        p=root/name
        if p.suffix not in (".rs",".S"):continue
        group="userspace" if p.name in ("desktop.S","ui_toolkit.S","report_app.S") else "shared" if name=="src/capability.rs" else "kernel_and_boot"
        lines=p.read_text().splitlines()
        groups[group]=groups.get(group,0)+sum(bool(line.strip()) for line in lines)
    return groups

def elf_load_bytes(path):
    data=path.read_bytes()
    assert data[:6]==b"\x7fELF\x02\x01","expected little-endian ELF64"
    off=struct.unpack_from("<Q",data,32)[0]
    size,count=struct.unpack_from("<HH",data,54)
    assert size>=56 and off+size*count<=len(data)
    return sum(struct.unpack_from("<Q",data,off+i*size+40)[0] for i in range(count) if struct.unpack_from("<I",data,off+i*size)[0]==1)

def collect(root):
    import tomllib
    n=root/"native"
    packages=tomllib.loads((n/"Cargo.lock").read_text())["package"]
    result={"source_nonblank_lines":sources(root),"external_packages":sum(p["name"]!="mbos-native" for p in packages),"profiles":{}}
    for profile in PROFILES:
        elf=n/"target"/("iso-"+profile)/"boot/kernel"
        iso=n/"target"/("mbos-native.iso" if profile=="probe" else "mbos-workspace.iso")
        result["profiles"][profile]={"kernel_bytes":elf.stat().st_size,"load_bytes":elf_load_bytes(elf),"iso_bytes":iso.stat().st_size}
    return result

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--baseline",type=pathlib.Path)
    p.add_argument("--output",type=pathlib.Path,default=ROOT/"native/target/metrics.json")
    a=p.parse_args()
    now=collect(ROOT)
    before=collect(a.baseline) if a.baseline else None
    errors=[]
    for profile,values in now["profiles"].items():
        for metric,value in values.items():
            if value>LIMIT[metric]:errors.append(f"{profile} {metric}: {value} > {LIMIT[metric]}")
            if before:
                old=before["profiles"][profile][metric]
                # Small changes have a fixed allowance; large changes require
                # an explicit reviewed budget update, not a silent bypass.
                allowance=max(4096,old//10)
                if value>old+allowance:errors.append(f"{profile} {metric}: growth {value-old} > {allowance}")
    if now["external_packages"]>LIMIT["external_packages"]:errors.append("new native dependency requires reviewed budget update")
    if before:
        old=sum(before["source_nonblank_lines"].values())
        new=sum(now["source_nonblank_lines"].values())
        if new-old>max(100,old//10):errors.append(f"source growth {new-old} exceeds allowance")
    report={"current":now,"baseline":before,"limits":LIMIT,"violations":errors}
    a.output.parent.mkdir(parents=True,exist_ok=True)
    a.output.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,indent=2))
    if errors:raise SystemExit("Native footprint guard failed: "+"; ".join(errors))
if __name__=="__main__":main()

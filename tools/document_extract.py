"""Bounded host extractors. Output canonical UTF-8 text with source location markers."""
import pathlib, subprocess, tempfile, zipfile, xml.etree.ElementTree as ET, hashlib
MAX=8*1024*1024
def extract(path):
    path=pathlib.Path(path)
    if path.stat().st_size>MAX: raise ValueError("Original exceeds 8 MiB")
    raw=path.read_bytes(); ext=path.suffix.lower()
    mime={".txt":"text/plain",".md":"text/markdown",".pdf":"application/pdf",".docx":"application/vnd.openxmlformats-officedocument.wordprocessingml.document",".xlsx":"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"}
    if ext not in mime: raise ValueError("Unsupported file extension")
    if ext in (".txt",".md"): text=raw.decode("utf-8")
    elif ext==".pdf":
        with tempfile.TemporaryDirectory() as d:
            local=pathlib.Path(d)/"source.pdf";local.write_bytes(raw)
            result=subprocess.run(["pdftotext","-layout",str(local),"-"],capture_output=True,timeout=30,check=True)
        pages=result.stdout.decode("utf-8").split("\f")
        if not any(p.strip() for p in pages): raise ValueError("No extractable PDF text; OCR required")
        text="\n".join(f"[page {i+1}]\n{p}" for i,p in enumerate(pages) if p.strip())
    else:
        with zipfile.ZipFile(path) as z:
            if sum(x.file_size for x in z.infolist())>32*1024*1024: raise ValueError("Expanded archive too large")
            def xml(name):
                data=z.read(name)
                if b"<!DOCTYPE" in data.upper() or b"<!ENTITY" in data.upper(): raise ValueError("Unsafe XML declaration")
                return ET.fromstring(data)
            if ext==".docx":
                ns={"w":"http://schemas.openxmlformats.org/wordprocessingml/2006/main"}
                root=xml("word/document.xml")
                text="\n".join(f"[paragraph {i+1}] "+ "".join(t.text or "" for t in p.findall(".//w:t",ns)) for i,p in enumerate(root.findall(".//w:p",ns)))
            else:
                ns={"s":"http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
                strings=[]
                if "xl/sharedStrings.xml" in z.namelist():
                    strings=["".join(t.text or "" for t in si.findall(".//s:t",ns)) for si in xml("xl/sharedStrings.xml").findall("s:si",ns)]
                lines=[]
                for name in sorted(n for n in z.namelist() if n.startswith("xl/worksheets/sheet") and n.endswith(".xml")):
                    for c in xml(name).findall(".//s:c",ns):
                        v=c.findtext("s:v",default="",namespaces=ns)
                        if c.get("t")=="s": v=strings[int(v)]
                        if c.get("t")=="inlineStr": v="".join(t.text or "" for t in c.findall(".//s:t",ns))
                        formula=c.findtext("s:f",namespaces=ns)
                        if formula is not None: v=f"[formula not evaluated: {formula}; cached: {v}]"
                        lines.append(f"[{name} {c.get('r','?')}] {v}")
                text="\n".join(lines)
    if not text.strip() or len(text.encode())>1024*1024: raise ValueError("Empty or oversized extracted text")
    return text,{"sha256":hashlib.sha256(raw).hexdigest(),"hex":raw.hex(),"media_type":mime[ext],"extractor":"mbos-host-v1","filename":path.name}

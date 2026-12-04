import tempfile, pathlib, subprocess, zipfile, unittest
from document_extract import extract
class Extract(unittest.TestCase):
    def test_formats(self):
        with tempfile.TemporaryDirectory() as d:
            p=pathlib.Path(d)/"a.md";p.write_text("Project P42",encoding="utf-8")
            text,meta=extract(p);self.assertEqual(text,"Project P42");self.assertEqual(bytes.fromhex(meta["hex"]),p.read_bytes())
            p=pathlib.Path(d)/"a.docx"
            with zipfile.ZipFile(p,"w") as z:z.writestr("word/document.xml",'<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Budget 60000</w:t></w:r></w:p></w:body></w:document>')
            self.assertIn("[paragraph 1] Budget 60000",extract(p)[0])
            p=pathlib.Path(d)/"a.xlsx"
            with zipfile.ZipFile(p,"w") as z:z.writestr("xl/worksheets/sheet1.xml",'<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row><c r="A1"><v>60000</v></c></row></sheetData></worksheet>')
            self.assertIn("A1] 60000",extract(p)[0])
    def test_sandbox_parser_matches_host_extractor(self):
        """The Rust parser (run sandboxed by the broker) must give the same text on real deflate files."""
        binary=pathlib.Path(__file__).resolve().parents[1]/"target/debug/mbos"
        if not binary.exists():self.skipTest("cargo build first")
        with tempfile.TemporaryDirectory() as d:
            docx=pathlib.Path(d)/"r.docx";xlsx=pathlib.Path(d)/"r.xlsx"
            with zipfile.ZipFile(docx,"w",zipfile.ZIP_DEFLATED) as z:
                z.writestr("word/document.xml",'<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Budget &amp; plan</w:t></w:r></w:p><w:p/><w:p><w:r><w:t xml:space="preserve">60000 </w:t></w:r><w:r><w:t>EUR</w:t></w:r></w:p></w:body></w:document>')
            with zipfile.ZipFile(xlsx,"w",zipfile.ZIP_DEFLATED) as z:
                z.writestr("xl/sharedStrings.xml",'<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>Total</t></si><si><r><t>Rich</t></r><r><t> text</t></r></si></sst>')
                z.writestr("xl/worksheets/sheet1.xml",'<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1"><f>SUM(C1:C2)</f><v>60000</v></c><c r="C1" t="s"><v>1</v></c><c r="D1" t="inlineStr"><is><t>inline</t></is></c></row></sheetData></worksheet>')
                z.writestr("xl/worksheets/sheet2.xml",'<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><v>3.5</v></c></row></sheetData></worksheet>')
            for p in (docx,xlsx):
                rust=subprocess.run([str(binary),"extract",str(p)],capture_output=True,text=True,check=True).stdout
                self.assertEqual(rust,extract(p)[0],p.name)
if __name__=="__main__":unittest.main()

import tempfile, pathlib, zipfile, unittest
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
if __name__=="__main__":unittest.main()

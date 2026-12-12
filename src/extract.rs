//! Text extraction from untrusted documents (TXT, MD, DOCX, XLSX). Pure computation on bytes:
//! no files, clock, randomness or threads, so it can run inside the parser sandbox
//! (`runtime.rs`, v0.4 criterion 2). Output format matches `tools/document_extract.py`.
//! PDF is not supported here yet.
use crate::Result;
use std::collections::BTreeMap;

pub const MAX_INPUT: usize = 1024 * 1024;
const MAX_EXPANDED: usize = 32 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;

pub fn media_type(name: &str) -> Option<&'static str> {
    Some(
        match name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "txt" => "text/plain",
            "md" => "text/markdown",
            "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            _ => return None,
        },
    )
}

pub fn extract(name: &str, raw: &[u8]) -> Result<String> {
    if raw.len() > MAX_INPUT {
        return Err("original exceeds 1 MiB".into());
    }
    let kind = media_type(name).ok_or("unsupported file type")?;
    let text = if kind.starts_with("text/") {
        String::from_utf8(raw.to_vec())?
    } else {
        let zip = Zip::open(raw)?;
        if kind.ends_with("document") {
            docx(&zip.read("word/document.xml")?)?
        } else {
            xlsx(&zip)?
        }
    };
    if text.trim().is_empty() || text.len() > MAX_TEXT {
        return Err("empty or oversized extracted text".into());
    }
    Ok(text)
}

fn slice(b: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    b.get(at..at.checked_add(len).ok_or("zip: bad offset")?)
        .ok_or_else(|| "zip: truncated".into())
}
fn u16le(b: &[u8], at: usize) -> Result<usize> {
    let s = slice(b, at, 2)?;
    Ok(u16::from_le_bytes([s[0], s[1]]) as usize)
}
fn u32le(b: &[u8], at: usize) -> Result<usize> {
    let s = slice(b, at, 4)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

/// Minimal reader: central directory, stored or deflate entries, no ZIP64, no encryption.
struct Zip<'a> {
    raw: &'a [u8],
    entries: BTreeMap<String, (usize, usize, usize, usize)>,
}
impl<'a> Zip<'a> {
    fn open(raw: &'a [u8]) -> Result<Self> {
        let floor = raw.len().saturating_sub(22 + 65535);
        let end = (floor..raw.len().saturating_sub(21))
            .rev()
            .find(|&i| raw[i..].starts_with(&[0x50, 0x4b, 5, 6]))
            .ok_or("zip: no end record")?;
        let (count, mut at) = (u16le(raw, end + 10)?, u32le(raw, end + 16)?);
        let (mut entries, mut total) = (BTreeMap::new(), 0usize);
        for _ in 0..count {
            if slice(raw, at, 4)? != [0x50, 0x4b, 1, 2] {
                return Err("zip: bad directory".into());
            }
            let (flags, method) = (u16le(raw, at + 8)?, u16le(raw, at + 10)?);
            let (packed, size) = (u32le(raw, at + 20)?, u32le(raw, at + 24)?);
            let (n, e, c, local) = (
                u16le(raw, at + 28)?,
                u16le(raw, at + 30)?,
                u16le(raw, at + 32)?,
                u32le(raw, at + 42)?,
            );
            if flags & 1 != 0
                || packed == 0xFFFF_FFFF
                || size == 0xFFFF_FFFF
                || !matches!(method, 0 | 8)
            {
                return Err("zip: unsupported entry".into());
            }
            total = total
                .checked_add(size)
                .filter(|t| *t <= MAX_EXPANDED)
                .ok_or("expanded archive too large")?;
            let name = std::str::from_utf8(slice(raw, at + 46, n)?)?.to_owned();
            entries.insert(name, (method, packed, size, local));
            at += 46 + n + e + c;
        }
        Ok(Zip { raw, entries })
    }
    fn read(&self, name: &str) -> Result<String> {
        let &(method, packed, size, local) = self.entries.get(name).ok_or("zip: missing entry")?;
        if slice(self.raw, local, 4)? != [0x50, 0x4b, 3, 4] {
            return Err("zip: bad local header".into());
        }
        let data = slice(
            self.raw,
            local + 30 + u16le(self.raw, local + 26)? + u16le(self.raw, local + 28)?,
            packed,
        )?;
        let out = if method == 0 {
            data.to_vec()
        } else {
            miniz_oxide::inflate::decompress_to_vec_with_limit(data, size)
                .map_err(|_| "zip: inflate failed or exceeds declared size")?
        };
        if out.len() != size {
            return Err("zip: size mismatch".into());
        }
        let xml = String::from_utf8(out)?;
        let upper = xml.to_ascii_uppercase();
        if upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") {
            return Err("unsafe XML declaration".into());
        }
        Ok(xml)
    }
}

enum Ev<'a> {
    Start(&'a str, &'a str, bool),
    End(&'a str),
    Text(&'a str),
}
/// Tag stream of a well-formed document; comments and declarations skipped, other `<!` refused.
fn events(x: &str) -> Result<Vec<Ev<'_>>> {
    let (mut out, mut rest) = (Vec::new(), x);
    while let Some(i) = rest.find('<') {
        if i > 0 {
            out.push(Ev::Text(&rest[..i]));
        }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = &r[r.find("-->").ok_or("XML: open comment")? + 3..];
            continue;
        }
        if rest.starts_with("<!") {
            return Err("XML: unsupported markup".into());
        }
        let j = rest.find('>').ok_or("XML: open tag")?;
        let tag = &rest[1..j];
        rest = &rest[j + 1..];
        if tag.starts_with('?') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            out.push(Ev::End(name.trim()));
            continue;
        }
        let closed = tag.ends_with('/');
        let body = tag.trim_end_matches('/');
        out.push(Ev::Start(
            body.split(|c: char| c.is_whitespace()).next().unwrap_or(""),
            body,
            closed,
        ));
    }
    if !rest.is_empty() {
        out.push(Ev::Text(rest));
    }
    Ok(out)
}
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}
fn attr(body: &str, key: &str) -> Result<Option<String>> {
    for part in body.split_whitespace().skip(1) {
        if let Some(v) = part.strip_prefix(key).and_then(|v| v.strip_prefix('=')) {
            return Ok(Some(unescape(v.trim_matches(|c| c == '"' || c == '\''))?));
        }
    }
    Ok(None)
}
fn unescape(s: &str) -> Result<String> {
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let j = rest[i..].find(';').ok_or("XML: bad entity")? + i;
        out.push(match &rest[i + 1..j] {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            e => char::from_u32(match e.strip_prefix("#x") {
                Some(h) => u32::from_str_radix(h, 16)?,
                None => e.strip_prefix('#').ok_or("XML: unknown entity")?.parse()?,
            })
            .ok_or("XML: bad character")?,
        });
        rest = &rest[j + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn docx(xml: &str) -> Result<String> {
    let (mut paragraphs, mut current, mut in_text) = (Vec::new(), String::new(), false);
    for e in events(xml)? {
        match e {
            Ev::Start("w:p", _, closed) => {
                current.clear();
                if closed {
                    paragraphs.push(String::new());
                }
            }
            Ev::End("w:p") => paragraphs.push(std::mem::take(&mut current)),
            Ev::Start("w:t", _, closed) => in_text = !closed,
            Ev::End("w:t") => in_text = false,
            Ev::Text(t) if in_text => current.push_str(&unescape(t)?),
            _ => {}
        }
    }
    Ok(paragraphs
        .iter()
        .enumerate()
        .map(|(i, p)| format!("[paragraph {}] {p}", i + 1))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// (reference, type, cached value, formula, inline text) of the cell being read.
type Cell = (String, Option<String>, String, Option<String>, String);
fn xlsx(zip: &Zip) -> Result<String> {
    let mut strings = Vec::new();
    if zip.entries.contains_key("xl/sharedStrings.xml") {
        let (mut current, mut in_text) = (None::<String>, false);
        for e in events(&zip.read("xl/sharedStrings.xml")?)? {
            match e {
                Ev::Start(n, _, closed) if local(n) == "si" => {
                    if closed {
                        strings.push(String::new())
                    } else {
                        current = Some(String::new())
                    }
                }
                Ev::End(n) if local(n) == "si" => strings.push(current.take().unwrap_or_default()),
                Ev::Start(n, _, closed) if local(n) == "t" => in_text = !closed,
                Ev::End(n) if local(n) == "t" => in_text = false,
                Ev::Text(t) if in_text => {
                    if let Some(c) = current.as_mut() {
                        c.push_str(&unescape(t)?)
                    }
                }
                _ => {}
            }
        }
    }
    let mut lines = Vec::new();
    for name in zip
        .entries
        .keys()
        .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
    {
        let mut cell: Option<Cell> = None;
        let mut target = "";
        for e in events(&zip.read(name)?)? {
            match e {
                Ev::Start(n, body, closed) if local(n) == "c" => {
                    let c = (
                        attr(body, "r")?.unwrap_or_else(|| "?".into()),
                        attr(body, "t")?,
                        String::new(),
                        None,
                        String::new(),
                    );
                    if closed {
                        lines.push(format!("[{name} {}] ", c.0));
                    } else {
                        cell = Some(c);
                    }
                }
                Ev::Start(n, _, closed) if cell.is_some() => {
                    target = local(n);
                    if target == "f" {
                        if let Some(c) = cell.as_mut() {
                            c.3 = Some(String::new());
                        }
                    }
                    if closed {
                        target = "";
                    }
                }
                Ev::Text(t) => {
                    if let Some(c) = cell.as_mut() {
                        let t = unescape(t)?;
                        match target {
                            "v" => c.2.push_str(&t),
                            "f" => c.3.get_or_insert_with(String::new).push_str(&t),
                            "t" => c.4.push_str(&t),
                            _ => {}
                        }
                    }
                }
                Ev::End(n) if local(n) == "c" => {
                    if let Some((r, t, v, f, inline)) = cell.take() {
                        let mut v = match t.as_deref() {
                            Some("s") => strings
                                .get(v.trim().parse::<usize>()?)
                                .ok_or("xlsx: bad shared string")?
                                .clone(),
                            Some("inlineStr") => inline,
                            _ => v,
                        };
                        if let Some(f) = f {
                            v = format!("[formula not evaluated: {f}; cached: {v}]");
                        }
                        lines.push(format!("[{name} {r}] {v}"));
                    }
                }
                Ev::End(_) => target = "",
                _ => {}
            }
        }
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Stored (method 0) zip for fixtures; real files use deflate, covered by the Python cross-check.
    pub(crate) fn zip(files: &[(&str, &str)]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (name, body) in files {
            let (n, b, at) = (name.len() as u16, body.len() as u32, out.len() as u32);
            out.extend([0x50, 0x4b, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            out.extend(b.to_le_bytes());
            out.extend(b.to_le_bytes());
            out.extend(n.to_le_bytes());
            out.extend([0, 0]);
            out.extend(name.as_bytes());
            out.extend(body.as_bytes());
            dir.extend([
                0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]);
            dir.extend(b.to_le_bytes());
            dir.extend(b.to_le_bytes());
            dir.extend(n.to_le_bytes());
            dir.extend([0; 12]);
            dir.extend(at.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let (start, size, count) = (out.len() as u32, dir.len() as u32, files.len() as u16);
        out.extend(dir);
        out.extend([0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
        out.extend(count.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(size.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }
    #[test]
    fn formats_and_refusals() {
        let doc = zip(&[(
            "word/document.xml",
            r#"<?xml version="1.0"?><w:document xmlns:w="x"><w:body><w:p><w:r><w:t>Budget &amp; </w:t></w:r><w:r><w:t xml:space="preserve">60000</w:t></w:r></w:p><w:p/></w:body></w:document>"#,
        )]);
        assert_eq!(
            extract("a.docx", &doc).unwrap(),
            "[paragraph 1] Budget & 60000\n[paragraph 2] "
        );
        let sheet = zip(&[
            ("xl/sharedStrings.xml", "<sst><si><t>Total</t></si></sst>"),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet><sheetData><row><c r="A1" t="s"><v>0</v></c><c r="B1"><f>SUM(C1)</f><v>60000</v></c><c r="C1" t="inlineStr"><is><t>x</t></is></c><c r="D1"/></row></sheetData></worksheet>"#,
            ),
        ]);
        assert_eq!(extract("b.xlsx", &sheet).unwrap(), "[xl/worksheets/sheet1.xml A1] Total\n[xl/worksheets/sheet1.xml B1] [formula not evaluated: SUM(C1); cached: 60000]\n[xl/worksheets/sheet1.xml C1] x\n[xl/worksheets/sheet1.xml D1] ");
        assert_eq!(
            extract("n.md", "Project P42".as_bytes()).unwrap(),
            "Project P42"
        );
        let evil = zip(&[(
            "word/document.xml",
            r#"<!DOCTYPE x [<!ENTITY a "b">]><w:p><w:t>&a;</w:t></w:p>"#,
        )]);
        assert!(extract("e.docx", &evil)
            .unwrap_err()
            .to_string()
            .contains("unsafe XML"));
        assert!(extract("x.pdf", b"%PDF").is_err());
        assert!(extract("x.docx", b"not a zip").is_err());
        assert!(extract("x.txt", &vec![b'a'; MAX_INPUT + 1]).is_err());
        // Declared size lies: 40 MiB of zeros claimed, limit enforced before inflating.
        let mut bomb = zip(&[("word/document.xml", "x")]);
        let at = bomb.len() - 22 - (46 + "word/document.xml".len()) + 24; // central directory: uncompressed size
        bomb[at..at + 4].copy_from_slice(&(40u32 * 1024 * 1024).to_le_bytes());
        assert!(extract("b.docx", &bomb)
            .unwrap_err()
            .to_string()
            .contains("too large"));
    }
}

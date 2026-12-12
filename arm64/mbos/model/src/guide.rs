//! Fields and links declared by built-in guide files: trailing lines
//! `@field <key> <text>` and `@link <key> <guide file> live|pinned`.
//! Only the read-only system image supplies these; commits are still checked.
use crate::Error;
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Live,
    Pinned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideFile {
    pub body: String,
    pub fields: Vec<(String, String)>,
    pub links: Vec<(String, String, Link)>,
}

/// Trailing lines starting with '@' (after the last other line) are metadata.
pub fn parse(text: &str) -> Result<GuideFile, Error> {
    let body = body(text);
    let mut g = GuideFile {
        body: body.into(),
        fields: Vec::new(),
        links: Vec::new(),
    };
    let mut keys = Vec::new();
    for line in text[body.len()..].lines() {
        let mut words = line.splitn(3, ' ');
        let (kind, key, rest) = (
            words.next(),
            words.next().unwrap_or(""),
            words.next().unwrap_or("").trim(),
        );
        if !crate::semantic::valid_key(key) || rest.is_empty() || keys.contains(&key) {
            return Err(Error::Malformed);
        }
        keys.push(key);
        match kind {
            Some("@field") if rest.len() <= crate::semantic::MAX_VALUE => {
                g.fields.push((key.into(), rest.into()))
            }
            Some("@link") => {
                let (file, mode) = rest.split_once(' ').ok_or(Error::Malformed)?;
                let mode = match mode {
                    "live" => Link::Live,
                    "pinned" => Link::Pinned,
                    _ => return Err(Error::Malformed),
                };
                g.links.push((key.into(), file.into(), mode));
            }
            _ => return Err(Error::Malformed),
        }
    }
    if keys.len() > crate::semantic::MAX_PROPERTIES {
        return Err(Error::Malformed);
    }
    Ok(g)
}

/// The text without its trailing metadata lines.
pub fn body(text: &str) -> &str {
    let mut end = text.len();
    for line in text.split_inclusive('\n').rev() {
        if !line.starts_with('@') {
            break;
        }
        end -= line.len();
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_text_has_no_metadata() {
        let g = parse("Title\nbody\n").unwrap();
        assert_eq!(
            (g.body.as_str(), g.fields.len(), g.links.len()),
            ("Title\nbody\n", 0, 0)
        );
    }
    #[test]
    fn trailing_metadata_is_parsed_and_removed() {
        let g = parse("Links\ntext\n@field topic Collegamenti\n@link see 02-primi-passi.txt live\n@link version 04-storia-e-ripristino.txt pinned\n").unwrap();
        assert_eq!(g.body, "Links\ntext\n");
        assert_eq!(g.fields, [("topic".into(), "Collegamenti".into())]);
        assert_eq!(
            g.links,
            [
                ("see".into(), "02-primi-passi.txt".into(), Link::Live),
                (
                    "version".into(),
                    "04-storia-e-ripristino.txt".into(),
                    Link::Pinned
                ),
            ]
        );
    }
    #[test]
    fn at_sign_inside_body_is_text() {
        let g = parse("T\n@field a b\nmore\n").unwrap();
        assert_eq!(
            (g.body.as_str(), g.fields.len()),
            ("T\n@field a b\nmore\n", 0)
        );
    }
    #[test]
    fn guide_metadata_errors_do_not_lose_text() {
        for bad in [
            "T\n@colour x y\n",
            "T\n@link a f.txt sometimes\n",
            "T\n@field b@d x\n",
            "T\n@field a \n",
            "T\n@field a x\n@field a y\n",
        ] {
            assert_eq!(parse(bad), Err(Error::Malformed), "{bad:?}");
            assert_eq!(body(bad), "T\n", "{bad:?}");
        }
    }
}

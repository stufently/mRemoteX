//! Refuses a file on which the XML parser would work for minutes: it compares every
//! attribute of an element with the others, and copies the namespaces into every element
//! that adds one. A real file has about 200 attributes and one namespace.

use super::OpenError;
use super::text::damaged_after;

const MAX_ATTRIBUTES: usize = 1000;
const MAX_NAMESPACES: usize = 100;

pub(super) fn check(text: &str) -> Result<(), OpenError> {
    let mut namespaces = 0;
    let mut at = 0;
    while let Some(start) = text[at..].find('<') {
        at += start;
        let rest = &text[at..];
        let skipped = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")];
        let skipped = skipped.iter().find(|(open, _)| rest.starts_with(open));
        let length = match skipped {
            Some((open, close)) => rest[open.len()..]
                .find(close)
                .map(|end| open.len() + end + close.len()),
            None => tag(rest, &mut namespaces).map_err(|end| damaged_after(&text[..at + end]))?,
        };
        // It never ends: the parser says where.
        let Some(length) = length else {
            break;
        };
        at += length;
    }
    Ok(())
}

/// The length of the tag, if it ends. The error is the place where it has too much.
fn tag(text: &str, namespaces: &mut usize) -> Result<Option<usize>, usize> {
    let bytes = text.as_bytes();
    let (mut attributes, mut quote) = (0, None);
    for (place, &byte) in bytes.iter().enumerate() {
        match quote {
            Some(end) if byte == end => quote = None,
            Some(_) => {}
            None => match byte {
                b'"' | b'\'' => quote = Some(byte),
                b'>' => return Ok(Some(place + 1)),
                b'=' => attributes += 1,
                b'x' if bytes[place..].starts_with(b"xmlns") => *namespaces += 1,
                _ => {}
            },
        }
        if attributes > MAX_ATTRIBUTES || *namespaces > MAX_NAMESPACES {
            return Err(place);
        }
    }
    Ok(None)
}

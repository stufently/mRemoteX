//! The XML of the file, and the one that can be encrypted inside of it.

use roxmltree::{Document, Error, Node, ParsingOptions};
use zeroize::Zeroizing;

use super::OpenError;
use super::guard;
use super::header::{Header, header, is_true};
use super::records::{Record, records};
use super::text::{damaged_after, decode};

const MAX_XML_NODES: u32 = 200_000;

pub(super) struct File {
    pub(super) header: Header,
    pub(super) content: Content,
}

pub(super) enum Content {
    Open(Vec<Record>),
    /// As a whole.
    Encrypted {
        text: String,
        /// The error if it is damaged. Nobody could find a place inside of it.
        damaged: OpenError,
    },
}

pub(super) fn read(text: &str) -> Result<File, OpenError> {
    if !text.contains('<') {
        // Before format 2.6 an encrypted file had nothing else in it.
        let is_base64 = |c: char| c.is_ascii_alphanumeric() || "+/=".contains(c);
        let text = text.trim();
        return Err(if !text.is_empty() && text.chars().all(is_base64) {
            OpenError::EncryptedOtherwise
        } else {
            OpenError::NotConfCons
        });
    }
    let document = parse(text)?;
    let root = document.root_element();
    // Its name has a prefix in some versions.
    if root.tag_name().name() != "Connections" {
        return Err(OpenError::NotConfCons);
    }
    let header = header(root)?;
    let content = if !is_true(root, "FullFileEncryption") {
        Content::Open(records(root)?)
    } else if header.encryption.is_some() {
        encrypted(&document, root)
    } else {
        return Err(OpenError::EncryptedOtherwise);
    };
    Ok(File { header, content })
}

/// The entries of a file that was encrypted as a whole. They have no root of their own.
pub(super) fn read_inside(bytes: &[u8]) -> Result<Vec<Record>, OpenError> {
    let text = decode(bytes)?;
    let (begin, end) = ("<Connections>", "</Connections>");
    // Its full size from the start: one that grows leaves copies behind.
    let size = begin.len() + text.len() + end.len();
    let mut whole = Zeroizing::new(String::with_capacity(size));
    for part in [begin, &text, end] {
        whole.push_str(part);
    }
    records(parse(&whole)?.root_element())
}

fn encrypted(document: &Document, root: Node) -> Content {
    let text = root.children().find(Node::is_text);
    let place = document.text_pos_at(text.unwrap_or(root).range().start);
    Content::Encrypted {
        text: text
            .and_then(|node| node.text())
            .unwrap_or_default()
            .to_owned(),
        damaged: OpenError::Damaged {
            line: place.row,
            column: place.col,
        },
    }
}

fn parse(text: &str) -> Result<Document<'_>, OpenError> {
    guard::check(text)?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|error| open_error(text, &error))
}

/// The errors of the parser quote the file, so only the place is taken.
fn open_error(text: &str, error: &Error) -> OpenError {
    match error {
        Error::NodesLimitReached => OpenError::TooMany,
        Error::NoRootNode => OpenError::NotConfCons,
        // They have no place of their own: the rest of the file is missing.
        Error::UnexpectedEndOfStream | Error::UnclosedRootNode => damaged_after(text),
        _ => {
            let place = error.pos();
            OpenError::Damaged {
                line: place.row,
                column: place.col,
            }
        }
    }
}

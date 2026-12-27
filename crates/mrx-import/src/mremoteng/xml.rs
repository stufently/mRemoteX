//! The XML of the file as a flat list. Nobody walks into folders by recursion: a file can
//! be one long chain.

use std::collections::HashMap;

use mrx_core::MAX_IMPORT_NODES;
use roxmltree::{Document, Error, Node, ParsingOptions};

use super::OpenError;
use super::guard;
use super::text::damaged_after;

const MAX_XML_NODES: u32 = 200_000;
/// More would take hours.
const ITERATIONS: std::ops::RangeInclusive<u32> = 1000..=1_000_000;

pub(super) struct File {
    /// Two numbers: 2.10 is newer than 2.9.
    pub(super) version: (u32, u32),
    /// By the method that is supported. Says nothing about the password of the file.
    pub(super) can_be_decrypted: bool,
    /// As a whole: there are no records then.
    pub(super) is_encrypted: bool,
    /// A folder comes before what is in it.
    pub(super) records: Vec<Record>,
}

/// An entry with its texts as they are in the file.
pub(super) struct Record {
    /// The number of its folder. None: at the top.
    pub(super) parent: Option<usize>,
    pub(super) is_folder: bool,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) protocol: String,
    pub(super) host: String,
    pub(super) port: String,
    pub(super) user: String,
    /// Encrypted.
    pub(super) password: String,
    pub(super) command: String,
    pub(super) tunnel: String,
    pub(super) credentials_from: String,
    pub(super) inherits: Inherits,
}

/// Never at the top: there is nothing above.
pub(super) struct Inherits {
    pub(super) port: bool,
    pub(super) user: bool,
    pub(super) password: bool,
    pub(super) command: bool,
    pub(super) credentials: bool,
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
    guard::check(text)?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        ..ParsingOptions::default()
    };
    let document =
        Document::parse_with_options(text, options).map_err(|error| open_error(text, &error))?;
    let root = document.root_element();
    // Its name has a prefix in some versions.
    if root.tag_name().name() != "Connections" {
        return Err(OpenError::NotConfCons);
    }
    let version = version(root).ok_or(OpenError::NotConfCons)?;
    let can_be_decrypted = version >= (2, 6) && has_known_encryption(root);
    let is_encrypted = is_true(root, "FullFileEncryption");
    if is_encrypted && !can_be_decrypted {
        return Err(OpenError::EncryptedOtherwise);
    }
    Ok(File {
        version,
        can_be_decrypted,
        is_encrypted,
        records: if is_encrypted {
            Vec::new()
        } else {
            records(root)?
        },
    })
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

fn version(root: Node) -> Option<(u32, u32)> {
    let text = root.attribute("ConfVersion")?.trim();
    let (major, minor) = text.split_once(['.', ',']).unwrap_or((text, "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// What is missing has the value that mRemoteNG would take.
fn has_known_encryption(root: Node) -> bool {
    let is = |name, value: &str| {
        let found = root.attribute(name).unwrap_or(value).trim();
        found.eq_ignore_ascii_case(value)
    };
    let iterations = root.attribute("KdfIterations").unwrap_or("1000").trim();
    is("EncryptionEngine", "AES")
        && is("BlockCipherMode", "GCM")
        && iterations
            .parse()
            .is_ok_and(|count| ITERATIONS.contains(&count))
}

fn is_true(node: Node, name: &str) -> bool {
    let value = node.attribute(name).unwrap_or_default();
    value.trim().eq_ignore_ascii_case("true")
}

fn records(root: Node) -> Result<Vec<Record>, OpenError> {
    let mut records = Vec::new();
    let mut folders = HashMap::new();
    let entries = root
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "Node");
    for (count, node) in entries.enumerate() {
        if count == MAX_IMPORT_NODES {
            return Err(OpenError::TooMany);
        }
        let above = node.parent().filter(|&above| above != root);
        let parent = above.map(|above| folders.get(&above.id()).copied());
        // In a server or in something unknown: mRemoteNG does not show it either.
        if parent == Some(None) {
            continue;
        }
        let record = record(node, parent.flatten());
        if record.is_folder {
            folders.insert(node.id(), records.len());
        }
        records.push(record);
    }
    Ok(records)
}

fn record(node: Node, parent: Option<usize>) -> Record {
    let text = |name| node.attribute(name).unwrap_or_default().to_owned();
    let inherits = |name| parent.is_some() && is_true(node, name);
    Record {
        parent,
        is_folder: text("Type").trim().eq_ignore_ascii_case("Container"),
        id: text("Id"),
        name: text("Name"),
        description: text("Descr"),
        protocol: text("Protocol"),
        host: text("Hostname"),
        port: text("Port"),
        user: text("Username"),
        password: text("Password"),
        command: text("OpeningCommand"),
        tunnel: text("SSHTunnelConnectionName"),
        credentials_from: text("ExternalCredentialProvider"),
        inherits: Inherits {
            port: inherits("InheritPort"),
            user: inherits("InheritUsername"),
            password: inherits("InheritPassword"),
            command: inherits("InheritOpeningCommand"),
            credentials: inherits("InheritExternalCredentialProvider"),
        },
    }
}

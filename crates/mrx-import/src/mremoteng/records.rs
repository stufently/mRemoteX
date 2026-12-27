//! The entries of the file as a flat list. Nobody walks into folders by recursion: a file
//! can be one long chain.

use std::collections::HashMap;

use mrx_core::MAX_IMPORT_NODES;
use roxmltree::Node;

use super::OpenError;
use super::header::is_true;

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

/// A folder comes before what is in it.
pub(super) fn records(root: Node) -> Result<Vec<Record>, OpenError> {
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

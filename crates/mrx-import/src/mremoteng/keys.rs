//! The key by which a second import finds a node again.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use mrx_core::{Origin, OriginSource};
use sha2::{Digest, Sha256};

use super::records::Record;

/// A GUID has 36.
const MAX_ID_BYTES: usize = 256;

#[derive(Default)]
pub(super) struct Keys {
    used: HashSet<String>,
    numbers: HashMap<String, usize>,
}

impl Keys {
    /// A connection has its `Id`. A folder has its place, the names from the top to it:
    /// until late 2026 mRemoteNG gave every folder a new `Id` each time it read the file.
    /// So a folder of the same name in the same place is the same folder, and one with a new
    /// name is another one. A connection without an `Id` has its place, too. The names are the
    /// ones of the file, also an empty one: what stands for it in the tree is the address, and
    /// somebody can correct that. The place is kept as a hash: the names could be long, and the
    /// key is in every node of the folder.
    pub(super) fn take(&mut self, record: &Record, folder: Option<&Origin>) -> Origin {
        let id = record.id.trim();
        let key = if record.is_folder || id.is_empty() || id.len() > MAX_ID_BYTES {
            let folder = folder.map_or("", |folder| &folder.key);
            let kind = if record.is_folder { "folder" } else { "node" };
            place(&[folder, kind, &record.name])
        } else {
            id.to_owned()
        };
        Origin {
            source: OriginSource::MremoteNg,
            key: self.numbered(key),
        }
    }

    /// The second one with the same key gets `#2`. Entries that are skipped count, too:
    /// somebody can correct them, and the others keep their keys.
    fn numbered(&mut self, key: String) -> String {
        let number = self.numbers.entry(key.clone()).or_default();
        loop {
            *number += 1;
            let key = match *number {
                1 => key.clone(),
                number => format!("{key}#{number}"),
            };
            if self.used.insert(key.clone()) {
                return key;
            }
        }
    }
}

fn place(parts: &[&str]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
        // Is in none of them: XML cannot have it.
        hash.update([0]);
    }
    let mut key = "path:".to_owned();
    for byte in &hash.finalize()[..16] {
        // Writing to a text cannot fail.
        let _ = write!(key, "{byte:02x}");
    }
    key
}

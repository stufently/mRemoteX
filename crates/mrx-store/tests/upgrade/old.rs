//! What earlier programs have left.

use serde_json::Value;

use super::*;
use mrx_store::vault_to_json;

pub const TREE: &str = "connections.json";
pub const TABS: &str = "session.json";
pub const VAULT: &str = "vault.mrx";

/// A file of an earlier program, and what the first save keeps.
pub struct Old {
    pub files: Files,
    pub document: Document,
    pub name: &'static str,
    /// The new name of this file.
    pub copy: &'static str,
    /// Of all files that get another version, in the order in which they are kept.
    pub copies: Vec<(&'static str, &'static str)>,
}

impl Old {
    pub fn all() -> Vec<Self> {
        let tree = (TREE, "connections.json.v1");
        let tabs = (TABS, "session.json.v1");
        let vault = |version| (VAULT, copy_of_vault(version));
        [
            (open_files(1), tree, vec![tree, tabs]),
            (open_files(1), tabs, vec![tree, tabs]),
            (open_files(2), tabs, vec![tabs]),
            (vault_files(1), vault(1), vec![vault(1)]),
            (vault_files(2), vault(2), vec![vault(2)]),
        ]
        .map(|((files, document), (name, copy), copies)| Self {
            files,
            document,
            name,
            copy,
            copies,
        })
        .into()
    }

    /// Byte for byte, and no other copy.
    pub fn assert_kept(&self, after: &Files, context: &str) {
        for (name, copy) in &self.copies {
            assert!(after.get(*copy) == Some(&self.files[*name]), "{context}");
        }
        let found = after.keys().filter(|name| {
            let is_other = [".v", ".outside-"].iter().any(|part| name.contains(part));
            is_other || name.ends_with(".new")
        });
        let copies = self.copies.iter().map(|(_, copy)| copy);
        assert!(found.eq(copies), "{context}: {:?}", names(after));
    }

    /// Writes this file.
    pub fn part(&self, document: &Document) -> Part {
        match self.name {
            TABS => Part::Session(document.session.clone()),
            _ => connections(document),
        }
    }

    /// Something new in what `part` writes.
    pub fn changed(&self) -> Document {
        let mut document = self.document.clone();
        if self.name == TABS {
            document.session.active = Some(0);
        } else {
            server(&mut document, "b.example");
        }
        document
    }
}

/// The number counts the versions of both parts. 1: both have version 1. 2: only the tree has
/// version 2.
pub fn copy_of_vault(version: u32) -> &'static str {
    match version {
        1 => "vault.mrx.v1",
        2 => "vault.mrx.v2",
        _ => panic!("no such version"),
    }
}

/// Version 1 is the same without what is new.
fn make_older(tree: Option<&mut Value>, session: &mut Value) {
    if let Some(tree) = tree {
        assert_eq!(tree["version"], 2);
        tree["version"] = 1.into();
    }
    assert_eq!(session["version"], 2);
    session["version"] = 1.into();
    for field in ["folders", "launch", "clipboard"] {
        assert!(session.as_object_mut().unwrap().remove(field).is_some());
    }
}

/// What a program has left without a master password. `version`: that of the tree.
pub fn open_files(version: u32) -> (Files, Document) {
    let (document, _) = example();
    let disk = share(FailingDisk::new::<String>([]));
    save_all(&mut store(&disk), &document);
    let mut files = files_of(&disk);
    let [mut tree, mut session] =
        [TREE, TABS].map(|name| serde_json::from_slice::<Value>(&files[name]).unwrap());
    make_older((version == 1).then_some(&mut tree), &mut session);
    files.insert(TREE.to_owned(), tree.to_string().into_bytes());
    files.insert(TABS.to_owned(), session.to_string().into_bytes());
    (files, document)
}

/// The same with a master password.
pub fn vault_files(version: u32) -> (Files, Document) {
    let (document, _) = example();
    let json = vault_to_json(&document, &[].into()).unwrap();
    let mut parts: Value = serde_json::from_slice(&json).unwrap();
    let mut session = parts["session"].take();
    let tree = (version == 1).then_some(&mut parts["connections"]);
    make_older(tree, &mut session);
    parts["session"] = session;
    let vault = vault_with(parts.to_string().as_bytes());
    ([(VAULT.to_owned(), vault)].into(), document)
}

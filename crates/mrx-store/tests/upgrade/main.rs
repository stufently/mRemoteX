//! The first save after a program of version 1: its file stays under another name.

#[path = "../common/mod.rs"]
mod common;
mod copies;
mod errors;
#[path = "../common/link.rs"]
mod link;
mod links;
mod master;
mod turning_on;
mod unfinished;

use std::sync::{Arc, Mutex};

use mrx_core::Document;
use mrx_store::{
    DataFile, Disk, FailingDisk, Opened, Part, Store, connections_from_json, open_on, vault_to_json,
};

use common::*;

type Shared = Arc<Mutex<FailingDisk>>;

const TREE: &str = "connections.json";
const VAULT: &str = "vault.mrx";

/// The same content as version 1 has written it. In a vault only the tree has version 2.
fn as_version_1(json: &[u8]) -> Vec<u8> {
    let json = str::from_utf8(json).unwrap();
    assert_eq!(json.matches("\"version\": 2").count(), 1);
    json.replace("\"version\": 2", "\"version\": 1")
        .into_bytes()
}

/// What a program of version 1 has left, without a master password.
fn open_files() -> (Files, Document) {
    let (document, _) = example();
    let disk = share(FailingDisk::new::<String>([]));
    save_all(&mut store(&disk), &document);
    let mut files = files_of(&disk);
    let json = as_version_1(&files[TREE]);
    files.insert(TREE.to_owned(), json);
    (files, document)
}

/// The same with a master password.
fn vault_files() -> (Files, Document) {
    let (document, _) = example();
    let json = vault_to_json(&document, &[].into()).unwrap();
    let vault = vault_with(&as_version_1(&json));
    ([(VAULT.to_owned(), vault)].into(), document)
}

fn share(disk: FailingDisk) -> Shared {
    Arc::new(Mutex::new(disk))
}

fn files_of(disk: &Shared) -> Files {
    disk.lock().unwrap().files()
}

fn start(disk: &Shared) -> Opened {
    let own: Box<dyn Disk> = Box::new(disk.clone());
    open_on(own, home()).unwrap()
}

/// With the password if there is one.
fn store(disk: &Shared) -> Box<Store> {
    read(disk).0
}

fn read(disk: &Shared) -> (Box<Store>, Document) {
    let (store, document, warnings) = match start(disk) {
        Opened::Ready(store, document, warnings) => (store, document, warnings),
        opened => unlock(opened).unwrap(),
    };
    assert_eq!(warnings, []);
    (store, document)
}

/// Writes a file as another program does.
fn put(disk: &Shared, name: &str, content: &[u8]) {
    let mut disk = disk.lock().unwrap();
    disk.write_new("theirs", content).unwrap();
    disk.rename("theirs.new", name).unwrap();
    disk.sync_dir().unwrap();
}

/// The files with something in them.
fn names(files: &Files) -> Vec<&str> {
    let files = files.iter().filter(|(_, content)| !content.is_empty());
    files.map(|(name, _)| name.as_str()).collect()
}

fn copy_of(name: &str) -> String {
    format!("{name}.v1")
}

/// One change of every part.
fn changed(document: &Document) -> Document {
    let mut document = document.clone();
    server(&mut document, "b.example");
    document.known_hosts.push(host_key("b.example"));
    document.session.active = Some(0);
    document
}

fn parts(document: &Document) -> [Part; 3] {
    [
        connections(document),
        Part::KnownHosts(document.known_hosts.clone()),
        Part::Session(document.session.clone()),
    ]
}

/// Also if the first save is one of the tabs or of a key of a server.
#[test]
fn old_file_is_kept_before_the_first_save() {
    for ((files, document), name) in [(open_files(), TREE), (vault_files(), VAULT)] {
        let old = &files[name];
        let copy = copy_of(name);
        for first in 0..3 {
            let disk = share(FailingDisk::new(files.clone()));
            let (mut store, read_document) = read(&disk);
            assert!(read_document == document);
            assert!(files_of(&disk) == files, "opening writes nothing");

            let mut expected = document.clone();
            let changed = changed(&document);
            match first {
                0 => {
                    (expected.tree, expected.secrets) =
                        (changed.tree.clone(), changed.secrets.clone())
                }
                1 => expected.known_hosts.clone_from(&changed.known_hosts),
                _ => expected.session = changed.session.clone(),
            }
            let part = parts(&changed).into_iter().nth(first).unwrap();
            assert_eq!(store.save(part).unwrap(), []);
            assert!(files_of(&disk)[&copy] == *old, "{name}, part {first}");

            // Neither another start nor another save touches it.
            drop(store);
            let (mut store, read_document) = read(&disk);
            assert!(read_document == expected);
            for document in [&changed, &document, &changed] {
                save_all(&mut store, document);
            }
            let after = files_of(&disk);
            assert!(after[&copy] == *old, "{name}, part {first}");
            assert!(after[name] != *old);
            let others = after
                .keys()
                .filter(|name| name.contains(".v") || name.ends_with(".new"));
            assert_eq!(others.collect::<Vec<_>>(), [&copy]);
            if name == TREE {
                assert!(connections_from_json(&after[TREE]).unwrap() == changed.tree);
                assert!(after[TREE].starts_with(b"{\n  \"version\": 2,"));
            }
        }
    }
}

#[test]
fn a_real_folder_keeps_the_old_file() {
    let (old, document) = open_files();
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in &old {
        std::fs::write(dir.path().join(name), content).unwrap();
    }
    let (mut store, read, _) = open(dir.path());
    assert!(read == document);
    store.save(connections(&changed(&document))).unwrap();
    let after = files(dir.path());
    assert!(after[&copy_of(TREE)] == old[TREE] && after["connections.json.bak"] == old[TREE]);
}

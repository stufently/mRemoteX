//! The first save after an earlier program: its files stay under other names.

#[path = "../common/mod.rs"]
mod common;
mod copies;
mod errors;
#[path = "../common/link.rs"]
mod link;
mod links;
mod master;
mod old;
mod turning_on;
mod unfinished;

use std::sync::{Arc, Mutex};

use mrx_core::Document;
use mrx_store::{
    DataFile, Disk, FailingDisk, Opened, Part, Store, connections_from_json, open_on,
    session_from_json,
};

use common::*;
use old::*;

type Shared = Arc<Mutex<FailingDisk>>;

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

/// One change of every part.
fn changed(document: &Document) -> Document {
    let mut document = document.clone();
    server(&mut document, "b.example");
    document.known_hosts.push(host_key("b.example"));
    document.session.active = Some(0);
    let id = document.tree.children(None)[0];
    document.session.remember_folder(id, "~/billing".to_owned());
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
fn old_files_are_kept_before_the_first_save() {
    for old in Old::all() {
        let Old { files, name, .. } = &old;
        for first in 0..3 {
            let context = format!("{}, part {first}", old.copy);
            let disk = share(FailingDisk::new(files.clone()));
            let (mut store, read_document) = read(&disk);
            assert!(read_document == old.document);
            assert!(files_of(&disk) == *files, "opening writes nothing");

            let mut expected = old.document.clone();
            let changed = changed(&old.document);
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
            old.assert_kept(&files_of(&disk), &context);

            // Neither another start nor another save touches it.
            drop(store);
            let (mut store, read_document) = read(&disk);
            assert!(read_document == expected);
            for document in [&changed, &old.document, &changed] {
                save_all(&mut store, document);
            }
            let after = files_of(&disk);
            old.assert_kept(&after, &context);
            assert!(after[*name] != files[*name]);
            if *name != VAULT {
                assert!(connections_from_json(&after[TREE]).unwrap() == changed.tree);
                assert!(session_from_json(&after[TABS]).unwrap() == changed.session);
                for (name, version) in [(TREE, 2), (TABS, 3)] {
                    let start = format!("{{\n  \"version\": {version},");
                    assert!(after[name].starts_with(start.as_bytes()));
                }
            }
        }
    }
}

#[test]
fn a_real_folder_keeps_the_old_files() {
    let (old, document) = open_files(1);
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in &old {
        std::fs::write(dir.path().join(name), content).unwrap();
    }
    let (mut store, read, _) = open(dir.path());
    assert!(read == document);
    store.save(connections(&changed(&document))).unwrap();
    let after = files(dir.path());
    for name in ["connections.json.v1", "connections.json.bak"] {
        assert!(after[name] == old[TREE], "{name}");
    }
    assert!(after["session.json.v1"] == old[TABS] && after[TABS] == old[TABS]);
}

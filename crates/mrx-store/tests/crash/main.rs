//! A stop, a power loss and a full disk at every step of the store.

mod answers;
mod changes;
mod changing;
#[path = "../common/mod.rs"]
mod common;
mod consent;
mod disk_errors;
mod full_disk;
mod key_time;
mod late_copies;
mod losses;
mod meddler;
mod meddling;
mod odd_disk;
mod old_copies;
mod outside_changes;
mod power_loss;
mod question;
mod resolving;
mod starting_over;
mod stops;
mod taking_back;
mod turning_off;
mod turning_on;
mod unreadable;
mod vault;

use std::sync::{Arc, Mutex};

use mrx_core::{Document, NodeId};
use mrx_store::{Disk, FailingDisk, Opened, Store, StoreError, Warning, open_on};

use common::*;

type Shared = Arc<Mutex<FailingDisk>>;

fn share(disk: FailingDisk) -> Shared {
    Arc::new(Mutex::new(disk))
}

fn look(disk: &Shared) -> FailingDisk {
    disk.lock().unwrap().clone()
}

fn start(disk: &Shared) -> Opened {
    let own: Box<dyn Disk> = Box::new(disk.clone());
    open_on(own, home()).unwrap()
}

/// The next start of the program.
fn restart(disk: FailingDisk) -> (Box<Store>, Document, Vec<Warning>) {
    ready(start(&share(FailingDisk::new(disk.files()))))
}

/// A disk where these documents were saved one after the other.
fn saved(documents: &[&Document]) -> FailingDisk {
    let disk = share(FailingDisk::new::<String>([]));
    let (mut store, ..) = ready(start(&disk));
    for document in documents {
        save_all(&mut store, document);
    }
    FailingDisk::new(look(&disk).files())
}

/// The numbers of the first operation of `act` and of the one after its last.
fn operations<T>(
    before: &FailingDisk,
    open: impl Fn(&Shared) -> T,
    act: impl Fn(T),
) -> (usize, usize) {
    let disk = share(before.clone());
    let opened = open(&disk);
    let first = look(&disk).operations();
    act(opened);
    (first, look(&disk).operations())
}

/// For a transition that the first error ends: what fails together with number `a`. That is `a`
/// alone, every operation up to `ended`, where the program takes back what it has done, some of
/// the next try, or the last one. `ended` is the number after the last operation if only `a`
/// fails. A later error meets the next try, as if it were the first error.
fn second(a: usize, ended: usize, end: usize) -> impl Iterator<Item = usize> {
    (a..ended.max(a + 5)).chain([end])
}

fn store(disk: &Shared) -> Box<Store> {
    ready(start(disk)).0
}

/// Another program replaces the tree.
fn write_outside(disk: &Shared, content: &[u8]) {
    replace_outside(disk, "connections.json", content);
}

fn replace_outside(disk: &Shared, name: &str, content: &[u8]) {
    let mut disk = disk.lock().unwrap();
    // Not over a `.new` of ours.
    disk.write_new("theirs", content).unwrap();
    disk.rename("theirs.new", name).unwrap();
    disk.sync_dir().unwrap();
}

fn has(disk: &FailingDisk, content: &[u8]) -> bool {
    disk.files().values().any(|file| file == content)
}

/// One server whose address and password change together.
struct Steps {
    id: NodeId,
    /// Every document has the password of its address.
    documents: Vec<Document>,
}

fn steps() -> Steps {
    let mut document = Document::default();
    let id = server(&mut document, "a.example");
    let mut documents = Vec::new();
    for host in ["a.example", "b.example", "c.example"] {
        set_host(&mut document, id, host);
        set_password(&mut document, id, Some(host));
        documents.push(document.clone());
    }
    Steps { id, documents }
}

impl Steps {
    /// Which document this is, and whether its password is there. Panics if the password
    /// belongs to another address.
    fn which(&self, read: &Document, context: &str) -> (usize, bool) {
        let host = host(read, self.id);
        let same = |document: &Document| read.tree == document.tree;
        let step = self.documents.iter().position(same).expect(context);
        let password = password(read, self.id);
        if let Some(password) = password {
            assert_eq!(password, host, "{context}");
        }
        (step, password.is_some())
    }
}

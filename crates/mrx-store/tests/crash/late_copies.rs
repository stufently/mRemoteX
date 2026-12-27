//! A synchronization brings the old copy of a vault during a change of the master password.

use super::losses::{two_documents, vault_of};
use super::meddler::{brings, meddled};
use super::*;
use mrx_store::{Erased, MasterError};
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

const OLD: &str = "vault.mrx.v1";
const UNFINISHED: &str = "vault.mrx.v1.new";

type Act = fn(&mut Store) -> Result<Vec<Warning>, MasterError>;

/// The files before turning on and before a change, and a vault that a former password opens.
fn before() -> ([(FailingDisk, Act); 2], Vec<u8>) {
    let (old, document) = two_documents();
    let vault = vault_of(&[&old, &document]);
    let theirs = vault.files()["vault.mrx"].clone();
    let open = saved(&[&old, &document]);
    let on: Act = |store| turn_on(store, &[]);
    ([(open, on), (vault, |store| change(store, &[]))], theirs)
}

fn opened(opened: Opened) -> Box<Store> {
    match opened {
        Opened::Ready(store, ..) => store,
        opened => unlock(opened).unwrap().0,
    }
}

#[test]
fn turning_on_names_a_late_old_copy() {
    let ([(open, act), _], theirs) = before();
    for after in ["write vault.mrx", "rename vault.mrx", "erase session.json"] {
        for (name, is_named) in [
            (OLD, true),
            (UNFINISHED, true),
            // Nobody is asked about these either.
            ("vault.mrx.outside-1", false),
            ("vault.mrx.damaged-1", false),
            ("vault.mrx.locked-1", false),
        ] {
            let (disk, start) = meddled(&open, after, brings(name, theirs.clone()));
            let mut store = opened(start);
            let warnings = act(&mut store).unwrap();
            let expected = is_named.then(|| Warning::OldPasswordLeft(name.to_owned()));
            assert_eq!(warnings, Vec::from_iter(expected), "{after}: {name}");
            assert!(store.has_master_password());
            assert!(look(&disk).files()[name] == theirs, "{after}: {name}");
        }
    }
}

/// Brings `UNFINISHED` with the new vault and gives it its name `calls` reads and lists later.
struct Renaming {
    disk: Shared,
    theirs: Vec<u8>,
    /// None: the new vault is not there yet.
    seen: Option<Arc<AtomicUsize>>,
    count: Arc<AtomicUsize>,
    calls: usize,
}

impl Renaming {
    fn call(&self) {
        let Some(seen) = &self.seen else { return };
        if seen.fetch_add(1, Ordering::Relaxed) == self.calls {
            self.disk.lock().unwrap().rename(UNFINISHED, OLD).unwrap();
        }
    }
}

impl Disk for Renaming {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.call();
        self.disk.read(name)
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        self.disk.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.disk.write_new(name, bytes)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.disk.rename(from, to)?;
        if to == "vault.mrx" {
            replace_outside(&self.disk, UNFINISHED, &self.theirs);
            self.seen = Some(self.count.clone());
        }
        Ok(())
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        self.disk.erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.disk.sync_dir()
    }

    /// The rename comes right after the list.
    fn list(&self) -> io::Result<Vec<String>> {
        let list = self.disk.list();
        self.call();
        list
    }
}

#[test]
fn turning_on_names_a_copy_that_gets_its_name() {
    let ([(open, act), _], theirs) = before();
    named_all_the_time(&open, act, &theirs);
}

#[test]
fn a_change_names_a_copy_that_gets_its_name() {
    let ([_, (vault, act)], theirs) = before();
    named_all_the_time(&vault, act, &theirs);
}

/// It is always there, under one name or the other.
fn named_all_the_time(before: &FailingDisk, act: Act, theirs: &[u8]) {
    let mut runs = 0;
    for calls in 0.. {
        let disk = share(before.clone());
        let count = Arc::new(AtomicUsize::new(0));
        let own = Renaming {
            disk: disk.clone(),
            theirs: theirs.to_vec(),
            seen: None,
            count: count.clone(),
            calls,
        };
        let mut store = opened(open_on(Box::new(own), home()).unwrap());
        let warnings = act(&mut store).unwrap();
        let names = [OLD, UNFINISHED].map(|name| Warning::OldPasswordLeft(name.to_owned()));
        assert_eq!(warnings.len(), 1, "after {calls}: {warnings:?}");
        assert!(names.contains(&warnings[0]), "after {calls}: {warnings:?}");
        if count.load(Ordering::Relaxed) <= calls {
            break;
        }
        runs += 1;
    }
    assert!(runs > 2, "{runs}");
}

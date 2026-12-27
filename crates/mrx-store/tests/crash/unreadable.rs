//! A file that cannot be read now, or that came at a bad moment, is not damaged and not ours.

use super::losses::{two_documents, vault_of};
use super::*;
use mrx_store::{DataFile, Erased, Keep, OpenError, UnlockFailure, connections_to_json, finish};
use std::io;

pub type Read = io::Result<Option<Vec<u8>>>;

/// A disk that changes what is read.
pub struct Reads<F>(pub Shared, pub F);

impl<F: Fn(&str, Read) -> Read + Send> Disk for Reads<F> {
    fn read(&self, name: &str) -> Read {
        self.1(name, self.0.read(name))
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        self.0.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.0.write_new(name, bytes)
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.0.rename(from, to)
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        self.0.erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.0.sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.0.list()
    }
}

/// Another program has this file open for a moment.
pub fn without(disk: &Shared, hidden: &'static str) -> Box<dyn Disk> {
    Box::new(Reads(disk.clone(), move |name: &str, content| {
        match name == hidden {
            true => Err(io::ErrorKind::PermissionDenied.into()),
            false => content,
        }
    }))
}

/// "Damaged" would offer the previous copy in the place of a good file.
#[test]
fn a_file_that_cannot_be_read_is_not_damaged() {
    let (old, document) = two_documents();
    let before = saved(&[&old, &document]);
    for file in [
        DataFile::Connections,
        DataFile::Secrets,
        DataFile::KnownHosts,
        DataFile::Session,
    ] {
        let disk = share(before.clone());
        let error = open_on(without(&disk, file.name()), home()).err().unwrap();
        assert!(
            matches!(&error, OpenError::Io(named, _) if *named == file),
            "{error:?}"
        );
        assert!(look(&disk).files() == before.files());
        assert!(ready(start(&disk)).1 == document);
    }
}

/// The first save of ours has failed, and then somebody else has begun one.
#[test]
fn an_unfinished_file_of_somebody_else_is_not_written_over() {
    let (theirs, document) = two_documents();
    let theirs = connections_to_json(&theirs.tree).unwrap().to_vec();
    let empty = FailingDisk::new::<String>([]);
    let (first, end) = operations(&empty, store, |mut store| {
        store.save(connections(&document)).unwrap();
    });
    let mut left = 0;
    for failed in first..end {
        let disk = share(empty.clone().fail([failed]));
        let mut store = store(&disk);
        if store.save(connections(&document)).is_ok() {
            continue;
        }
        let files = look(&disk).files();
        if files.contains_key("connections.json") || !files.contains_key("connections.json.new") {
            continue;
        }
        disk.lock()
            .unwrap()
            .write_new("connections.json", &theirs)
            .unwrap();
        let error = store.save(connections(&document)).unwrap_err();
        assert!(
            matches!(error, StoreError::ChangedOutside(DataFile::Connections)),
            "{error:?}"
        );
        assert!(has(&look(&disk), &theirs), "failed {failed}");
        left += 1;
    }
    assert!(left > 0);
}

/// The files themselves go after this, so a bad copy would be the only one.
#[test]
fn an_answer_erases_nothing_whose_copy_is_different() {
    let (old, newer) = two_documents();
    let open_files = saved(&[&newer]).files();
    let mut files = open_files.clone();
    files.extend(vault_of(&[&old]).files());
    let disk = share(FailingDisk::new(files));
    let own = Reads(disk.clone(), |name: &str, content: Read| {
        let mut content = content?;
        if let Some(content) = content.as_mut().filter(|_| name.contains(".outside-")) {
            content[0] ^= 1;
        }
        Ok(content)
    });
    let waiting = conflict(open_on(Box::new(own), home()).unwrap());
    assert!(waiting.resolve(&MASTER.into(), Keep::Vault).is_err());
    let after = look(&disk).files();
    for (name, content) in &open_files {
        assert!(after[name] == *content, "{name}");
    }
}

/// It can be the only place of the last save.
#[test]
fn an_unfinished_file_that_cannot_be_read_is_not_erased() {
    let (old, document) = two_documents();
    let tree = connections_to_json(&document.tree).unwrap().to_vec();
    let new = "connections.json.new";
    let files = [(new.to_owned(), tree.clone())];
    let disk = share(FailingDisk::new(files.clone()));
    assert!(finish(without(&disk, new).as_mut(), DataFile::Connections).is_err());
    assert!(look(&disk).files()[new] == tree);

    // Next to a vault.
    let vault = vault_of(&[&old]).files();
    for name in [new, "connections.json"] {
        let mut files = vault.clone();
        files.insert(name.to_owned(), tree.clone());
        let disk = share(FailingDisk::new(files.clone()));
        let failure = unlock(open_on(without(&disk, name), home()).unwrap())
            .err()
            .unwrap();
        assert!(
            matches!(failure, UnlockFailure::Io(DataFile::Connections, _)),
            "{name}: {failure:?}"
        );
        assert!(look(&disk).files() == files, "{name}");
    }

    // A vault that a new start would put aside.
    let mut files = vault.clone();
    let new = "vault.mrx.new";
    files.insert(
        new.to_owned(),
        vault_of(&[&document]).files()["vault.mrx"].clone(),
    );
    let disk = share(FailingDisk::new(files.clone()));
    let waiting = locked(open_on(without(&disk, new), home()).unwrap());
    assert!(waiting.start_over(&[]).is_err());
    assert!(look(&disk).files()[new] == files[new]);
}

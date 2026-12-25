//! A disk that does something else than it says while the master password is turned on.

use super::*;
use std::io;

use mrx_store::{DataFile, Erased, MasterError, read_header};

#[derive(Clone, Copy, PartialEq)]
enum Odd {
    /// What was written reads back with another byte.
    NewIsDifferent,
    /// The same, but only under the final name.
    VaultIsDifferent,
    VaultIsUnreadable,
    /// The rename has worked, but it returns an error.
    RenameLies,
    /// A synchronization brings this file while the key is made.
    Appears(&'static str),
}

struct OddDisk {
    disk: Shared,
    odd: Odd,
}

impl Disk for OddDisk {
    fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let mut content = self.disk.read(name)?;
        let odd = match name {
            "vault.mrx.new" => self.odd == Odd::NewIsDifferent,
            "vault.mrx" => self.odd == Odd::VaultIsDifferent,
            _ => false,
        };
        if name == "vault.mrx" && self.odd == Odd::VaultIsUnreadable && content.is_some() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(content) = content.as_mut().filter(|_| odd) {
            let middle = content.len() / 2;
            content[middle] ^= 1;
        }
        Ok(content)
    }

    fn is_link(&self, name: &str) -> io::Result<bool> {
        self.disk.is_link(name)
    }

    fn write_new(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.disk.write_new(name, bytes)?;
        if let Odd::Appears(theirs) = self.odd
            && name == "vault.mrx"
        {
            self.disk.write_new("theirs", &vault())?;
            self.disk.rename("theirs.new", theirs)?;
        }
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.disk.rename(from, to)?;
        if to == "vault.mrx" && self.odd == Odd::RenameLies {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    fn erase(&mut self, name: &str) -> io::Result<Erased> {
        self.disk.erase(name)
    }

    fn sync_dir(&mut self) -> io::Result<()> {
        self.disk.sync_dir()
    }

    fn list(&self) -> io::Result<Vec<String>> {
        self.disk.list()
    }
}

#[test]
fn the_open_files_stay_until_the_vault_is_seen() {
    let (document, _) = example();
    let before = saved(&[&document]);
    for odd in [
        Odd::NewIsDifferent,
        Odd::VaultIsDifferent,
        Odd::VaultIsUnreadable,
        Odd::RenameLies,
        Odd::Appears("vault.mrx"),
        Odd::Appears("vault.mrx.bak"),
    ] {
        let disk = share(before.clone());
        let own = OddDisk {
            disk: disk.clone(),
            odd,
        };
        let (mut store, ..) = ready(open_on(Box::new(own), home()).unwrap());
        let result = turn_on(&mut store, &[]);
        let mut after = look(&disk).files();
        let next = store.save(mrx_store::Part::Session(document.session.clone()));
        match odd {
            Odd::NewIsDifferent => {
                let error = result.unwrap_err();
                assert!(
                    matches!(error, MasterError::Store(StoreError::Io(..))),
                    "{error:?}"
                );
                assert!(after == before.files());
                next.unwrap();
            }
            Odd::VaultIsDifferent | Odd::VaultIsUnreadable => {
                let restart = StoreError::RestartNeeded;
                let error = result.unwrap_err();
                assert_eq!(error.to_string(), restart.to_string());
                assert_eq!(next.unwrap_err().to_string(), restart.to_string());
                assert!(after.remove("vault.mrx").is_some());
                assert!(after == before.files());
            }
            Odd::Appears(name) => {
                let error = result.unwrap_err();
                assert!(
                    matches!(
                        error,
                        MasterError::Store(StoreError::ChangedOutside(DataFile::Vault))
                    ),
                    "{error:?}"
                );
                // Theirs is whole, ours is gone, and the open files are as they were.
                assert!(read_header(&after.remove(name).unwrap()).is_ok());
                assert!(after == before.files());
                assert!(!store.has_master_password());
                next.unwrap_err();
                store.keep_mine(DataFile::Vault).unwrap();
                save_all(&mut store, &document);
            }
            Odd::RenameLies => {
                assert_eq!(result.unwrap(), []);
                assert!(store.has_master_password());
                assert!(after.keys().eq(["vault.mrx"]));
                // The save has the same bad luck, and the same good end.
                next.unwrap_err();
                let disk = share(FailingDisk::new(look(&disk).files()));
                assert!(unlock(start(&disk)).unwrap().1 == document);
            }
        }
    }
}

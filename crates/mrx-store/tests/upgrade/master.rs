//! A change of the master password as the first write, and what it does with old copies.

use std::collections::BTreeSet;

use super::*;
use mrx_store::{MasterError, Warning};

pub fn off(store: &mut Store) -> Result<Vec<Warning>, MasterError> {
    store.remove_master_password(&MASTER.into())
}

pub fn is_vault(name: &&str) -> bool {
    name.starts_with(VAULT)
}

#[test]
fn master_password_leaves_no_old_copy() {
    // Turned on.
    let cases = PROGRAMS.map(|program| [(program, false), (program, true)]);
    for (version, saved_before) in cases.into_iter().flatten() {
        let (files, document) = open_files(version);
        let disk = share(FailingDisk::new(files));
        let mut store = store(&disk);
        if saved_before {
            let known_hosts = document.known_hosts.clone();
            store.save(Part::KnownHosts(known_hosts)).unwrap();
            let after = files_of(&disk);
            assert!(after.contains_key(copy_of_tabs(version)));
            assert_eq!(after.contains_key("connections.json.v1"), version == 1);
        }
        assert_eq!(turn_on(&mut store, &[]).unwrap(), []);
        assert_eq!(names(&files_of(&disk)), [VAULT]);
        let changed = changed(&document);
        save_all(&mut store, &changed);
        assert_eq!(names(&files_of(&disk)), [VAULT, "vault.mrx.bak"]);
        assert!(read(&disk).1 == changed);
    }

    // Changed: nobody is asked about a copy that is not there.
    for version in PROGRAMS {
        let (files, document) = vault_files(version);
        let disk = share(FailingDisk::new(files));
        let mut store = store(&disk);
        assert_eq!(change(&mut store, &[]).unwrap(), []);
        save_all(&mut store, &changed(&document));
        let after = files_of(&disk);
        assert_eq!(names(&after), [VAULT, "vault.mrx.bak"]);
        assert!(
            after
                .values()
                .all(|file| opens(file, NEW) && !opens(file, MASTER))
        );
    }
}

/// The rule of the vaults under former passwords: it goes when a person has agreed.
#[test]
fn a_change_asks_about_old_vaults() {
    let (mut files, document) = vault_files(2);
    files.insert(copy_of_vault(1).to_owned(), files[VAULT].clone());
    let disk = share(FailingDisk::new(files));
    let mut store = store(&disk);
    save_all(&mut store, &document);
    let extra = store.extra_files().unwrap();
    let older = extra.older_password;
    assert_eq!(names_of(&older), [1, 2].map(copy_of_vault));
    // The window says of these that they are from before an update.
    assert!(extra.older_version == older && extra.readable.is_empty());
    let error = change(&mut store, &[]).unwrap_err();
    assert!(matches!(error, MasterError::FilesLeft(names) if names == names_of(&older)));
    assert_eq!(change(&mut store, &older).unwrap(), []);
    assert_eq!(names(&files_of(&disk)), [VAULT, "vault.mrx.bak"]);
}

/// The copy went for a change that has failed. The vault is still the old one.
#[test]
fn a_failed_change_does_not_lose_the_old_vault() {
    let old = copy_of_vault(2);
    let (files, document) = vault_files(2);
    let mut before = files.clone();
    before.insert(old.to_owned(), files[VAULT].clone());
    for failed in 1..=3 {
        let disk = FailingDisk::new(before.clone());
        let first = {
            let disk = share(disk.clone());
            store(&disk);
            disk.lock().unwrap().operations()
        };
        let disk = share(disk.fail([first + failed]));
        let mut store = store(&disk);
        let agreed = shown(&store, &[old]);
        if change(&mut store, &agreed).is_ok() {
            continue;
        }
        store.save(connections(&changed(&document))).unwrap();
        assert!(files_of(&disk)[old] == files[VAULT], "failed {failed}");
    }
}

/// `first_write`: nothing was saved since the upgrade.
fn before_turning_off(version: u32, first_write: bool) -> (Files, Document) {
    let (files, document) = vault_files(version);
    let disk = share(FailingDisk::new(files));
    if !first_write {
        save_all(&mut store(&disk), &document);
        assert!(files_of(&disk).contains_key(copy_of_vault(version)));
    }
    (files_of(&disk), document)
}

#[test]
fn turning_off_leaves_no_old_vault() {
    for (version, first_write) in [(1, false), (2, true)] {
        let (files, document) = before_turning_off(version, first_write);
        let case = format!("version {version}, first {first_write}");
        let count = |disk: &Shared| disk.lock().unwrap().operations();
        let disk = share(FailingDisk::new(files.clone()));
        let mut first_store = store(&disk);
        let first = count(&disk);
        assert_eq!(off(&mut first_store).unwrap(), []);
        let end = count(&disk);
        assert!(!names(&files_of(&disk)).iter().any(is_vault));

        // An error at every step, and another try.
        let mut kept = 0;
        for failed in first..end {
            let context = format!("{case}, failed {failed}");
            let disk = share(FailingDisk::new(files.clone()).fail([failed]));
            let mut store = store(&disk);
            if let Err(error) = off(&mut store) {
                assert!(store.has_master_password(), "{context}");
                let now = files_of(&disk);
                let is_new = now[VAULT] != files[VAULT];
                kept +=
                    usize::from(is_new && now.get(copy_of_vault(version)) == Some(&files[VAULT]));
                assert!(read(&disk).1 == document, "{context}: {error}");
                off(&mut store).expect(&context);
            }
            let after = files_of(&disk);
            assert!(
                !names(&after).iter().any(is_vault),
                "{context}: {:?}",
                names(&after)
            );
            assert!(read(&disk).1 == document, "{context}");
        }

        // The vault that an older program can read is there as long as there is a new one.
        assert!(!first_write || kept > 5, "{kept}");

        // A stop at every step, with every lost name, on a system that promises nothing.
        let disk = FailingDisk::new(files.clone()).recording();
        let disk = share(disk.without_dir_sync());
        off(&mut store(&disk)).unwrap();
        let moments = disk.lock().unwrap().moments();
        let mut seen = BTreeSet::new();
        for (stop, moment) in moments.iter().enumerate().skip(first) {
            let losses = moment.can_be_lost().into_iter().map(Some);
            for lost in losses.chain([None]) {
                let context = format!("{case}, stop {stop}, lost {lost:?}");
                let disk = moment.clone().lose(lost).after_power_loss();
                if !seen.insert(disk.files()) {
                    continue;
                }
                let disk = share(disk);
                let (mut store, read_document) = read(&disk);
                assert!(read_document == document, "{context}");
                if store.has_master_password() {
                    assert_eq!(off(&mut store).expect(&context), [], "{context}");
                }
                let after = files_of(&disk);
                assert!(
                    !names(&after).iter().any(is_vault),
                    "{context}: {:?}",
                    names(&after)
                );
            }
        }
    }
}

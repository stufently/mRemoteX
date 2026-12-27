//! A change of the master password as the first write, and what it does with old copies.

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
    let (files, document) = open_files();
    for saved_before in [false, true] {
        let disk = share(FailingDisk::new(files.clone()));
        let mut store = store(&disk);
        if saved_before {
            store.save(Part::Session(document.session.clone())).unwrap();
            assert!(files_of(&disk).contains_key(&copy_of(TREE)));
        }
        assert_eq!(turn_on(&mut store, &[]).unwrap(), []);
        assert_eq!(names(&files_of(&disk)), [VAULT]);
        let changed = changed(&document);
        save_all(&mut store, &changed);
        assert_eq!(names(&files_of(&disk)), [VAULT, "vault.mrx.bak"]);
        assert!(read(&disk).1 == changed);
    }

    // Changed: nobody is asked about a copy that is not there.
    let (files, document) = vault_files();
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

/// The rule of the vaults under former passwords: it goes when a person has agreed.
#[test]
fn a_change_asks_about_an_old_vault() {
    let (files, document) = vault_files();
    let disk = share(FailingDisk::new(files));
    let mut store = store(&disk);
    save_all(&mut store, &document);
    let older = store.extra_files().unwrap().older_password;
    assert_eq!(names_of(&older), [copy_of(VAULT)]);
    let error = change(&mut store, &[]).unwrap_err();
    assert!(matches!(error, MasterError::FilesLeft(names) if names == names_of(&older)));
    assert_eq!(change(&mut store, &older).unwrap(), []);
    assert_eq!(names(&files_of(&disk)), [VAULT, "vault.mrx.bak"]);
}

/// The copy went for a change that has failed. The vault is still the old one.
#[test]
fn a_failed_change_does_not_lose_the_old_vault() {
    let (files, document) = vault_files();
    let mut before = files.clone();
    before.insert(copy_of(VAULT), files[VAULT].clone());
    for failed in 1..=3 {
        let disk = FailingDisk::new(before.clone());
        let first = {
            let disk = share(disk.clone());
            store(&disk);
            disk.lock().unwrap().operations()
        };
        let disk = share(disk.fail([first + failed]));
        let mut store = store(&disk);
        let agreed = shown(&store, &[&copy_of(VAULT)]);
        if change(&mut store, &agreed).is_ok() {
            continue;
        }
        store.save(connections(&changed(&document))).unwrap();
        assert!(
            files_of(&disk)[&copy_of(VAULT)] == files[VAULT],
            "failed {failed}"
        );
    }
}

/// `first_write`: nothing was saved since the upgrade.
fn turned_off(first_write: bool) -> (Files, Document) {
    let (files, document) = vault_files();
    let disk = share(FailingDisk::new(files));
    if !first_write {
        save_all(&mut store(&disk), &document);
        assert!(files_of(&disk).contains_key(&copy_of(VAULT)));
    }
    (files_of(&disk), document)
}

#[test]
fn turning_off_leaves_no_old_vault() {
    for first_write in [true, false] {
        let (files, document) = turned_off(first_write);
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
            let context = format!("first {first_write}, failed {failed}");
            let disk = share(FailingDisk::new(files.clone()).fail([failed]));
            let mut store = store(&disk);
            if let Err(error) = off(&mut store) {
                assert!(store.has_master_password(), "{context}");
                let now = files_of(&disk);
                let is_new = now[VAULT] != files[VAULT];
                kept += usize::from(is_new && now.get(&copy_of(VAULT)) == Some(&files[VAULT]));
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
        for stop in first..=end {
            for lost in first..=stop {
                let context = format!("first {first_write}, stop {stop}, lost {lost}");
                let disk = FailingDisk::new(files.clone())
                    .stop_after(stop)
                    .lose([lost])
                    .without_dir_sync();
                let disk = share(disk);
                let _ = off(&mut store(&disk));
                let disk = share(disk.lock().unwrap().after_power_loss());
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

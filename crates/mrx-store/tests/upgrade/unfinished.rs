//! `connections.json.v1.new` and `vault.mrx.v1.new` next to a change of the master password.

use super::master::{is_vault, off};
use super::*;

/// A save has failed while it wrote the copy. The content can be whole or cut.
#[test]
fn unfinished_copy_is_removed() {
    let new = |name: &str| copy_of(name) + ".new";
    for part in [1, 2] {
        let (files, _) = open_files();
        let disk = share(FailingDisk::new(files.clone()));
        let mut on = store(&disk);
        put(&disk, &new(TREE), &files[TREE][..files[TREE].len() / part]);
        assert_eq!(turn_on(&mut on, &[]).unwrap(), []);
        assert_eq!(names(&files_of(&disk)), [VAULT]);

        // One that could not be deleted goes with the next password.
        put(&disk, &new(TREE), &files[TREE][..files[TREE].len() / part]);
        drop(on);
        store(&disk);
        assert_eq!(names(&files_of(&disk)), [VAULT]);

        let (files, document) = vault_files();
        for changes in [true, false] {
            let disk = share(FailingDisk::new(files.clone()));
            let mut store = store(&disk);
            if !changes {
                // Otherwise the copy is the first write, and takes this name.
                save_all(&mut store, &document);
            }
            put(
                &disk,
                &new(VAULT),
                &files[VAULT][..files[VAULT].len() / part],
            );
            let done = match changes {
                true => change(&mut store, &[]),
                false => off(&mut store),
            };
            assert_eq!(done.unwrap(), []);
            let after = files_of(&disk);
            assert!(!after.contains_key(&new(VAULT)) && !after.contains_key(&copy_of(VAULT)));
            assert_eq!(names(&after).iter().any(is_vault), changes);
        }
    }
}

/// Without the unfinished copy gone, the former password would open it.
#[test]
fn a_copy_that_cannot_be_deleted_stops_a_change() {
    let (files, document) = vault_files();
    let disk = share(FailingDisk::new(files.clone()));
    let mut store = store(&disk);
    put(&disk, &(copy_of(VAULT) + ".new"), &files[VAULT]);
    let next = disk.lock().unwrap().operations();
    let failing = disk.lock().unwrap().clone().fail([next]);
    *disk.lock().unwrap() = failing;
    change(&mut store, &[]).unwrap_err();
    assert!(files_of(&disk)[VAULT] == files[VAULT]);
    store.save(connections(&document)).unwrap();
    assert!(read(&disk).1 == document);
}

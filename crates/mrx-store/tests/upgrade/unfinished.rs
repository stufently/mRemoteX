//! `session.json.v1.new`, `vault.mrx.v2.new` and so on next to a change of the master password.

use super::master::{is_vault, off};
use super::*;

/// A save has failed while it wrote the copy. The content can be whole or cut.
#[test]
fn unfinished_copy_is_removed() {
    let of = |name: &str| format!("{name}.v1.new");
    for (part, name) in [(1, TREE), (2, TREE), (1, TABS), (2, TABS)] {
        let (files, _) = open_files(1);
        let disk = share(FailingDisk::new(files.clone()));
        let mut on = store(&disk);
        put(&disk, &of(name), &files[name][..files[name].len() / part]);
        assert_eq!(turn_on(&mut on, &[]).unwrap(), []);
        assert_eq!(names(&files_of(&disk)), [VAULT]);

        // One that could not be deleted goes with the next password.
        put(&disk, &of(name), &files[name][..files[name].len() / part]);
        drop(on);
        store(&disk);
        assert_eq!(names(&files_of(&disk)), [VAULT]);
    }

    for (part, version) in [(1, 1), (2, 1), (1, 2), (2, 2), (1, 3), (2, 3)] {
        let (files, document) = vault_files(version);
        let copy = copy_of_vault(version);
        let new = format!("{copy}.new");
        for changes in [true, false] {
            let disk = share(FailingDisk::new(files.clone()));
            let mut store = store(&disk);
            if !changes {
                // Otherwise the copy is the first write, and takes this name.
                save_all(&mut store, &document);
            }
            put(&disk, &new, &files[VAULT][..files[VAULT].len() / part]);
            let done = match changes {
                true => change(&mut store, &[]),
                false => off(&mut store),
            };
            assert_eq!(done.unwrap(), []);
            let after = files_of(&disk);
            assert!(!after.contains_key(&new) && !after.contains_key(copy));
            assert_eq!(names(&after).iter().any(is_vault), changes);
        }
    }
}

/// Without the unfinished copy gone, the former password would open it.
#[test]
fn a_copy_that_cannot_be_deleted_stops_a_change() {
    let (files, document) = vault_files(2);
    let disk = share(FailingDisk::new(files.clone()));
    let mut store = store(&disk);
    put(&disk, "vault.mrx.v2.new", &files[VAULT]);
    let next = disk.lock().unwrap().operations();
    let failing = disk.lock().unwrap().clone().fail([next]);
    *disk.lock().unwrap() = failing;
    change(&mut store, &[]).unwrap_err();
    assert!(files_of(&disk)[VAULT] == files[VAULT]);
    store.save(connections(&document)).unwrap();
    assert!(read(&disk).1 == document);
}

//! Saving with a master password, and the previous copy of the vault.

use super::question::Repaired;
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

use mrx_store::{Sums, VaultDamage, vault_to_json};

fn on(documents: &[&Document]) -> FailingDisk {
    let disk = share(FailingDisk::new::<String>([]));
    let (mut store, ..) = ready(start(&disk));
    turn_on(&mut store, &[]).unwrap();
    for document in documents {
        store.save(connections(document)).unwrap();
    }
    FailingDisk::new(look(&disk).files())
}

fn unlocked(disk: &Shared) -> Box<Store> {
    unlock(start(disk)).unwrap().0
}

/// The next start of the program.
fn read(disk: &FailingDisk) -> Document {
    let disk = share(FailingDisk::new(disk.files()));
    unlock(start(&disk)).unwrap().1
}

#[test]
fn a_save_to_the_vault_is_there_or_not() {
    let steps = steps();
    let before = on(&[&steps.documents[0]]);
    let save = |mut store: Box<Store>| store.save(connections(&steps.documents[1])).is_ok();
    let (first, end) = operations(&before, unlocked, |store| assert!(save(store)));
    for stop in first..=end {
        for lost in losses(first, stop) {
            let context = format!("stop {stop}, lost {lost:?}");
            let disk = before.clone().stop_after(stop).lose(lost);
            let disk = share(disk.without_dir_sync());
            let _ = save(unlocked(&disk));
            for disk in [look(&disk), look(&disk).after_power_loss()] {
                let (_, has_password) = steps.which(&read(&disk), &context);
                assert!(has_password, "{context}");
            }
        }
    }
}

/// Also if the new file was in place when the error came.
#[test]
fn a_save_to_the_vault_works_after_an_error() {
    let steps = steps();
    let before = on(&[&steps.documents[0]]);
    let (first, end) = operations(&before, unlocked, |mut store| {
        store.save(connections(&steps.documents[1])).unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = unlocked(&disk);
        let error = store.save(connections(&steps.documents[1])).unwrap_err();
        assert!(matches!(error, StoreError::Io(..)), "{error:?}");
        store.save(connections(&steps.documents[2])).unwrap();
        assert!(read(&look(&disk)) == steps.documents[2], "failed {failed}");
    }
}

/// Another computer saves at any moment of the start. The open files go only for the vault
/// that is there, and the window gets what is in it.
#[test]
fn a_vault_that_changes_during_the_start_is_the_one_that_counts() {
    let steps = steps();
    let mut files = saved(&[&steps.documents[0]]).files();
    let disk = share(FailingDisk::new(files.clone()));
    turn_on(&mut store(&disk), &[]).unwrap();
    files.insert(
        "vault.mrx".to_owned(),
        look(&disk).files()["vault.mrx"].clone(),
    );
    // It does not have the open files, so they must stay.
    let theirs = vault_with(&vault_to_json(&steps.documents[1], &Sums::new()).unwrap());
    let mut conflicts = 0;
    for before in 0.. {
        let disk = share(FailingDisk::new(files.clone()));
        let reads = Arc::new(AtomicUsize::new(0));
        let own = Repaired {
            disk: disk.clone(),
            name: "vault.mrx",
            reads: reads.clone(),
            before,
            content: theirs.clone(),
            late: Arc::default(),
        };
        let result = unlock(open_on(Box::new(own), home()).unwrap());
        if reads.load(Ordering::Relaxed) <= before {
            break;
        }
        let after = look(&disk).files();
        assert!(after["vault.mrx"] == theirs, "before read {before}");
        assert!(result.is_err(), "before read {before}");
        assert!(after.contains_key("connections.json"));
        conflicts += 1;
    }
    assert!(conflicts > 5);
}

#[test]
fn the_copy_of_a_damaged_vault_is_never_lost() {
    let steps = steps();
    let mut files = on(&[&steps.documents[0], &steps.documents[1]]).files();
    let copy = files["vault.mrx.bak"].clone();
    files.insert("vault.mrx".to_owned(), b"damaged".to_vec());
    // Old, and nobody may see it.
    files.insert("connections.json".to_owned(), b"{ old".to_vec());
    let before = FailingDisk::new(files);
    let open = |disk: &Shared| locked(start(disk));
    let (first, end) = operations(&before, open, |waiting| {
        waiting.use_previous_copy().unwrap();
    });
    for stop in first..=end {
        for lost in losses(first, stop) {
            let context = format!("stop {stop}, lost {lost:?}");
            let disk = before.clone().stop_after(stop).lose(lost);
            let disk = share(disk.without_dir_sync());
            let _ = open(&disk).use_previous_copy();
            for disk in [look(&disk), look(&disk).after_power_loss()] {
                let disk = share(FailingDisk::new(disk.files()));
                let mut waiting = open(&disk);
                assert!(has(&look(&disk), b"damaged"), "{context}");
                if let Some(damage) = waiting.damage() {
                    let previous_copy = true;
                    assert_eq!(damage, VaultDamage { previous_copy }, "{context}");
                    waiting = locked(waiting.use_previous_copy().unwrap());
                }
                assert!(look(&disk).files()["vault.mrx"] == copy, "{context}");
                let mut store = disk.lock().unwrap();
                store.erase("connections.json").unwrap();
                drop(store);
                let read = waiting.unlock(&MASTER.into()).ok().unwrap().1;
                assert!(read == steps.documents[0], "{context}");
            }
        }
    }
}

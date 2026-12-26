//! Answers that meet an error, and what is left of them after a power loss.

use super::*;
use mrx_store::DataFile;

/// An error in the middle of "keep mine": asking again finishes it.
#[test]
fn keep_mine_works_after_an_error() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let foreign = br#"{"version": 1, "nodes": []}"#;
    let changed = |disk: &Shared| {
        let store = store(disk);
        write_outside(disk, foreign);
        store
    };
    let (first, end) = operations(&before, changed, |mut store| {
        store.keep_mine(DataFile::Connections).unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = changed(&disk);
        assert!(store.keep_mine(DataFile::Connections).is_err());
        store.keep_mine(DataFile::Connections).unwrap();
        store.save(connections(&steps.documents[1])).unwrap();
        let disk = look(&disk);
        assert!(has(&disk, foreign), "failed {failed}");
        assert!(restart(disk).1 == steps.documents[1], "failed {failed}");
    }
}

/// The file has gone and theirs is only a whole `.new`. What this program has left there
/// itself is not put away as the version of somebody else.
#[test]
fn keep_mine_knows_its_own_unfinished_file() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let foreign = br#"{"version": 1, "nodes": []}"#;
    let changed = |disk: &Shared| {
        let store = store(disk);
        replace_outside(disk, "connections.json.new", foreign);
        disk.lock().unwrap().erase("connections.json").unwrap();
        store
    };
    let (first, end) = operations(&before, changed, |mut store| {
        store.keep_mine(DataFile::Connections).unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = changed(&disk);
        assert!(store.keep_mine(DataFile::Connections).is_err());
        store.keep_mine(DataFile::Connections).unwrap();
        let kept = named(&look(&disk).files(), "connections.json.outside-");
        assert!(kept == [foreign.to_vec()], "failed {failed}");
        assert!(restart(look(&disk)).1 == steps.documents[0]);
    }
}

/// The same for the passwords of another account.
#[test]
fn new_secrets_work_after_an_error() {
    let steps = steps();
    let before = saved(&[&steps.documents[0], &steps.documents[1]]);
    let open = |disk: &Shared| {
        let own: Box<dyn Disk> = Box::new(disk.clone());
        ready(open_on(own, Arc::new(FakeProtector("work"))).unwrap()).0
    };
    let (first, end) = operations(&before, open, |mut store| {
        store.start_new_secrets().unwrap();
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = open(&disk);
        if store.start_new_secrets().is_err() {
            // Stopped here, the next start is not one with a missing file.
            let stopped = FailingDisk::new(look(&disk).files());
            open(&share(stopped));
            store.start_new_secrets().unwrap();
        }
        store.save(connections(&steps.documents[2])).unwrap();
        let kept = named(&look(&disk).files(), "secrets.mrx.unreadable-");
        assert_eq!(kept.len(), 2, "failed {failed}");
    }
}

/// With `sync_dir`, what was answered with `Ok` stays after a power loss.
#[test]
fn an_answer_lasts() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let mine = before.files()["connections.json"].clone();
    let disk = share(before.clone().lose(0..100));
    let mut own = store(&disk);
    write_outside(&disk, br#"{"version": 1, "nodes": []}"#);
    own.keep_mine(DataFile::Connections).unwrap();
    let after = look(&disk).after_power_loss().files();
    assert_eq!(after["connections.json"], mine);

    let disk = share(before.lose(0..100));
    let away: Box<dyn Disk> = Box::new(disk.clone());
    let mut away = ready(open_on(away, Arc::new(FakeProtector("work"))).unwrap()).0;
    away.start_new_secrets().unwrap();
    let after = look(&disk).after_power_loss().files();
    assert!(!after.contains_key("secrets.mrx"));
}

/// The first save of a file ends with an error at any step, and then a copy of somebody
/// else comes. What this program has left there itself does not count.
#[test]
fn only_the_copy_of_somebody_else_stops_a_first_save() {
    let (document, _) = example();
    let save = |store: &mut Store| store.save(connections(&document));
    let empty = FailingDisk::new::<String>([]);
    let (first, end) = operations(&empty, store, |mut store| {
        save(&mut store).unwrap();
    });
    let theirs = b"{ theirs";
    for failed in first..end {
        let disk = share(empty.clone().fail([failed]));
        let mut own = store(&disk);
        save(&mut own).unwrap_err();
        let before = look(&disk);
        save(&mut own).unwrap();
        assert!(restart(look(&disk)).1.tree == document.tree);

        // The same once more, with their copy.
        let disk = share(empty.clone().fail([failed]));
        let mut own = store(&disk);
        save(&mut own).unwrap_err();
        replace_outside(&disk, "connections.json.bak", theirs);
        let error = save(&mut own).unwrap_err();
        let file = DataFile::Connections;
        assert!(
            matches!(error, mrx_store::StoreError::ChangedOutside(named) if named == file),
            "failed {failed}: {error:?}"
        );
        assert!(look(&disk).files().len() == before.files().len() + 1);
        own.keep_mine(file).unwrap();
        save(&mut own).unwrap();
        save(&mut own).unwrap();
        assert!(has(&look(&disk), theirs), "failed {failed}");
        assert!(restart(look(&disk)).1.tree == document.tree);
    }
}

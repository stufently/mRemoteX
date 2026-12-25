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

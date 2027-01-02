//! Operations that fail while the program goes on.

use super::losses::everywhere;
use super::*;

#[test]
fn a_full_disk_fails_one_save() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let save = |store: &mut Store, step: usize| store.save(connections(&steps.documents[step]));
    let (first, end) = operations(&before, store, |mut store| {
        save(&mut store, 1).unwrap();
    });
    for failed in first..end {
        // The same document again, or one that was changed meanwhile.
        for next in [1, 2] {
            let context = format!("failed {failed}, next {next}");
            let disk = share(before.clone().fail([failed]));
            let mut store = store(&disk);
            let error = save(&mut store, 1).unwrap_err();
            assert!(matches!(error, StoreError::Io(..)), "{context}: {error:?}");
            let (step, has_password) = steps.which(&restart(look(&disk)).1, &context);
            assert!(step < 2 && has_password, "{context}");

            save(&mut store, next).expect(&context);
            let (_, read, warnings) = restart(look(&disk));
            assert!(read == steps.documents[next], "{context}");
            assert_eq!(warnings, [], "{context}");
        }
    }
}

/// An error, then another document, and the power goes during that. What the error left in
/// place must keep its password too.
#[test]
fn a_power_loss_after_an_error_never_mixes() {
    let steps = steps();
    let before = saved(&[&steps.documents[0]]);
    let act = |mut store: Box<Store>| {
        for document in &steps.documents[1..] {
            let _ = store.save(connections(document));
        }
    };
    let (first, end) = operations(&before, store, act);
    for failed in first..first + (end - first) / 2 {
        let before = before.clone().fail([failed]);
        everywhere(&before, store, act, |disk, case| {
            let (_, has_password) = steps.which(&restart(disk).1, &case.text);
            // The worst without `sync_dir`: it is asked for again.
            let is_kept = has_password || !case.dir_sync_works;
            assert!(is_kept, "failed {failed}, {}", case.text);
        });
    }
}

/// The other files, and an error at every step until one save works.
#[test]
fn every_part_can_be_saved_again() {
    let (old, _) = example();
    let mut new = old.clone();
    new.known_hosts.push(host_key("b.example"));
    new.session.active = Some(0);
    let before = saved(&[&old]);
    let save = |store: &mut Store| {
        let known_hosts = mrx_store::Part::KnownHosts(new.known_hosts.clone());
        let session = mrx_store::Part::Session(new.session.clone());
        [store.save(known_hosts).is_ok(), store.save(session).is_ok()]
    };
    let (first, end) = operations(&before, store, |mut store| {
        assert_eq!(save(&mut store), [true, true]);
    });
    for failed in first..end {
        let disk = share(before.clone().fail([failed]));
        let mut store = store(&disk);
        assert_ne!(save(&mut store), [true, true], "failed {failed}");
        assert_eq!(save(&mut store), [true, true], "failed {failed}");
        assert!(restart(look(&disk)).1 == new, "failed {failed}");
    }
}

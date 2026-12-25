//! Operations that fail while the program goes on.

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
        // One more: an error can need another `sync_dir`.
        for stop in failed + 1..=end + 1 {
            for lost in [Vec::new(), (first..=end).collect()]
                .into_iter()
                .chain((first..=end).map(|n| vec![n]))
            {
                let context = format!("failed {failed}, stop {stop}, lost {lost:?}");
                let disk = before.clone().fail([failed]).stop_after(stop).lose(lost);
                let disk = share(disk);
                act(store(&disk));
                let read = restart(look(&disk).after_power_loss()).1;
                let (_, has_password) = steps.which(&read, &context);
                assert!(has_password, "{context}");
            }
        }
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

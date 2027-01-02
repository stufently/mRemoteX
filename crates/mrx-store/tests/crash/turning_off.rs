//! Turning the master password off, with everything that can go wrong.

use super::losses::{everywhere, next, two_documents, unlocked, vault_of, with_content};
use super::*;
use mrx_store::{Keep, MasterError, UnlockFailure};

const OPEN: [&str; 4] = [
    "connections.json",
    "known_hosts.json",
    "secrets.mrx",
    "session.json",
];

fn before() -> (FailingDisk, Document) {
    let (old, document) = two_documents();
    (vault_of(&[&old, &document]), document)
}

fn off(store: &mut Store) -> Result<Vec<Warning>, MasterError> {
    store.remove_master_password(&MASTER.into())
}

#[derive(PartialEq, Debug)]
enum State {
    Off,
    On,
    Asked,
}

/// Whatever is found and answered, the document is whole.
fn check(disk: &FailingDisk, is_right: impl Fn(&Document) -> bool, context: &str) -> State {
    let (after, opened) = next(disk);
    let waiting = match opened {
        Opened::Ready(_, read, warnings) => {
            assert!(is_right(&read), "{context}");
            assert_eq!(warnings, [], "{context}");
            return State::Off;
        }
        opened => locked(opened),
    };
    assert_eq!(waiting.damage(), None, "{context}");
    match waiting.unlock(&MASTER.into()) {
        Ok((_, read, warnings)) => {
            assert!(is_right(&read), "{context}");
            assert_eq!(warnings, [], "{context}");
            let left = with_content(&look(&after));
            let is_vault = |name: &String| name.starts_with("vault.mrx");
            assert!(left.iter().all(is_vault), "{context}: {left:?}");
            State::On
        }
        Err((_, UnlockFailure::Conflict { .. })) => {
            for keep in [Keep::OpenFiles, Keep::Vault] {
                let waiting = conflict(next(disk).1);
                let answer = waiting.resolve(&MASTER.into(), keep).ok().expect(context);
                assert!(is_right(&ready(answer).1), "{context}, {keep:?}");
            }
            State::Asked
        }
        Err((_, failure)) => panic!("{context}: {failure:?}"),
    }
}

#[test]
fn a_power_loss_while_turning_off_loses_nothing() {
    let (before, document) = before();
    let seen = Mutex::new([0, 0, 0]);
    let act = |mut store: Box<Store>| {
        let _ = off(&mut store);
    };
    everywhere(&before, unlocked, act, |disk, case| {
        let state = check(&disk, |read| *read == document, &case.text);
        if case.nothing_lost {
            assert!(state != State::Asked, "{}", case.text);
        }
        if case.finished && case.nothing_lost {
            assert_eq!(with_content(&disk), OPEN, "{}", case.text);
        }
        seen.lock().unwrap()[state as usize] += 1;
    });
    let seen = seen.into_inner().unwrap();
    assert!(seen.iter().all(|count| *count > 3), "{seen:?}");
}

/// The old vault can come back over newer open files, but never without a question.
#[test]
fn a_returned_vault_hides_no_newer_save() {
    let (before, document) = before();
    let mut newer = document.clone();
    server(&mut newer, "later.example");
    let (first, end) = operations(&before, unlocked, |mut store| {
        off(&mut store).unwrap();
    });
    let finished = end - first;
    let act = |mut store: Box<Store>| {
        if off(&mut store).is_ok() {
            let _ = store.save(connections(&newer));
        }
    };
    everywhere(&before, unlocked, act, |disk, case| {
        let is_right = |read: &Document| *read == document || *read == newer;
        let state = check(&disk, is_right, &case.text);
        if case.done > finished {
            assert!(state != State::On, "{}", case.text);
        }
    });
}

/// The program goes on after one or two errors. Whatever it said, the next save is found.
#[test]
fn errors_while_turning_off_hide_no_save() {
    let (before, document) = before();
    let mut changed = document.clone();
    changed.known_hosts.push(host_key("later.example"));
    let save =
        |store: &mut Store| store.save(mrx_store::Part::KnownHosts(changed.known_hosts.clone()));
    let store = |disk: &Shared| unlock(start(disk)).unwrap().0;
    let (first, end) = operations(&before, store, |mut store| {
        off(&mut store).unwrap();
    });
    let (mut kept, mut done, mut open) = (0, 0, 0);
    for a in first..end {
        // The reason if nothing else fails.
        let mut alone = None;
        let (_, ended) = operations(&before.clone().fail([a]), store, |mut store| {
            let _ = off(&mut store);
        });
        for b in second(a, ended, end + 1) {
            let context = format!("failed {a} and {b}");
            let disk = share(before.clone().fail([a, b]));
            let mut store = store(&disk);
            let result = off(&mut store);
            let left = with_content(&look(&disk)).into_iter();
            let left: Vec<_> = left.filter(|name| !name.starts_with("vault")).collect();
            match &result {
                Ok(_) => {}
                Err(MasterError::StillOpen { reason, files }) => {
                    assert_eq!(*files, left, "{context}");
                    assert_eq!(Some(reason.to_string()), alone, "{context}");
                    open += 1;
                }
                Err(_) => assert!(left.is_empty(), "{context}: nobody knows about {left:?}"),
            }
            if a == b {
                alone = result.as_ref().err().map(ToString::to_string);
            }
            if matches!(result, Err(MasterError::Store(StoreError::RestartNeeded))) {
                assert!(matches!(save(&mut store), Err(StoreError::RestartNeeded)));
                check(&look(&disk), |read| *read == document, &context);
                continue;
            }
            assert_eq!(result.is_err(), store.has_master_password(), "{context}");
            if result.is_ok() {
                assert_eq!(with_content(&look(&disk)), OPEN, "{context}");
                done += 1;
            } else {
                kept += 1;
            }
            if save(&mut store).is_err() {
                save(&mut store).expect(&context);
            }
            let state = check(&look(&disk), |read| *read == changed, &context);
            let expected = if result.is_ok() {
                State::Off
            } else {
                State::On
            };
            assert_eq!(state, expected, "{context}");
            // Another try works.
            if result.is_err() {
                if off(&mut store).is_err() {
                    off(&mut store).expect(&context);
                }
                let state = check(&look(&disk), |read| *read == changed, &context);
                assert_eq!(state, State::Off, "{context}");
            }
        }
    }
    assert!(kept > 10 && done > 0 && open > 5, "{kept} {done} {open}");
}

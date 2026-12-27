//! Changing the master password, with everything that can go wrong.

use super::losses::{everywhere, next, two_documents, unlocked, vault_of, with_content};
use super::*;
use mrx_store::MasterError;

/// A vault under the old password. A person agreed to delete it.
const EXTRA: &str = "vault.mrx.locked-1";

fn before() -> (FailingDisk, Document) {
    let (old, document) = two_documents();
    let mut files = vault_of(&[&old, &document]).files();
    files.insert(EXTRA.to_owned(), files["vault.mrx.bak"].clone());
    (FailingDisk::new(files), document)
}

fn act(store: &mut Store) -> Result<Vec<Warning>, MasterError> {
    let agreed = shown(store, &[EXTRA]);
    change(store, &agreed)
}

fn store(disk: &Shared) -> Box<Store> {
    unlock(start(disk)).unwrap().0
}

/// The next start. Whether the new password counts.
fn check(disk: &FailingDisk, document: &Document, context: &str) -> bool {
    let (disk, opened) = next(disk);
    let waiting = locked(opened);
    assert_eq!(waiting.damage(), None, "{context}");
    let (is_new, unlocked) = match waiting.unlock(&NEW.into()) {
        Ok(unlocked) => (true, unlocked),
        Err((waiting, _)) => (false, waiting.unlock(&MASTER.into()).ok().expect(context)),
    };
    assert!(unlocked.1 == *document, "{context}");
    assert_eq!(unlocked.2, [], "{context}");
    let after = look(&disk);
    let mut names = with_content(&after);
    if !is_new {
        names.retain(|name| name != EXTRA);
    }
    for name in names {
        let file = &after.files()[&name];
        assert_eq!(opens(file, NEW), is_new, "{context}: {name}");
        assert_eq!(opens(file, MASTER), !is_new, "{context}: {name}");
    }
    is_new
}

#[test]
fn a_power_loss_during_a_change_loses_nothing() {
    let (before, document) = before();
    let seen = Mutex::new([0, 0]);
    let act = |mut store: Box<Store>| {
        let _ = act(&mut store);
    };
    everywhere(&before, unlocked, act, |disk, case| {
        let is_new = check(&disk, &document, &case.text);
        assert!(
            is_new || !(case.finished && case.nothing_lost),
            "{}",
            case.text
        );
        seen.lock().unwrap()[usize::from(is_new)] += 1;
    });
    let seen = seen.into_inner().unwrap();
    assert!(seen[0] > 3 && seen[1] > 10, "{seen:?}");
}

/// The program goes on after one or two errors. What it said about the password is true.
#[test]
fn errors_during_a_change_hide_no_save() {
    let (before, document) = before();
    let mut changed = document.clone();
    changed.known_hosts.push(host_key("later.example"));
    let save =
        |store: &mut Store| store.save(mrx_store::Part::KnownHosts(changed.known_hosts.clone()));
    let (first, end) = operations(&before, store, |mut store| {
        act(&mut store).unwrap();
    });
    let (mut kept, mut done, mut named) = (0, 0, 0);
    for a in first..=end {
        for b in a..=end {
            let context = format!("failed {a} and {b}");
            let disk = share(before.clone().fail([a, b]));
            let mut store = store(&disk);
            let result = act(&mut store);
            let after = look(&disk);
            if matches!(result, Err(MasterError::Store(StoreError::RestartNeeded))) {
                assert!(matches!(save(&mut store), Err(StoreError::RestartNeeded)));
                check(&after, &document, &context);
                continue;
            }
            let password = if let Ok(warnings) = &result {
                for name in with_content(&after) {
                    let warning = Warning::OldPasswordLeft(name.clone());
                    let is_old = opens(&after.files()[&name], MASTER);
                    assert_eq!(is_old, warnings.contains(&warning), "{context}: {name}");
                    named += usize::from(is_old);
                    // After one error there is at least no copy.
                    assert!(!is_old || a != b, "{context}: {name}");
                }
                done += 1;
                NEW
            } else {
                kept += 1;
                MASTER
            };
            if save(&mut store).is_err() {
                save(&mut store).expect(&context);
            }
            let (disk, opened) = next(&look(&disk));
            let read = locked(opened)
                .unlock(&password.into())
                .ok()
                .expect(&context)
                .1;
            assert!(read == changed, "{context}");
            if password == NEW {
                let files = look(&disk).files();
                assert!(files.values().all(|file| !opens(file, MASTER)), "{context}");
            }
        }
    }
    assert!(kept > 3 && done > 3 && named > 0, "{kept} {done} {named}");
}

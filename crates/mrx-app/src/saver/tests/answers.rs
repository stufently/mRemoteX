//! Answers that fail, and answers that come twice.

use mrx_store::Kdf;

use super::*;

const MASTER: &str = "correct horse battery";

fn ask(saver: &Saver, answer: Answer) -> Step {
    saver.answer(answer).blocking_recv().unwrap()
}

/// The previous copy is gone since the question was shown: nothing is lost, and the user is
/// asked again.
#[test]
fn after_an_answer_that_fails_the_folder_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_owned();
    let copy = path.join("known_hosts.json.bak");
    fs::write(path.join("known_hosts.json"), "{ damaged").unwrap();
    fs::write(&copy, r#"{"version":1,"hosts":[]}"#).unwrap();
    let started = start(&path.clone(), move || open(&path));
    let step = started.first.blocking_recv().unwrap();
    assert!(matches!(step.found, Found::Problem(..)));
    fs::write(&copy, "{ damaged too").unwrap();
    let step = ask(&started.saver, Answer::UsePreviousCopy);
    let Found::Problem(problem, _) = step.found else {
        panic!("it did something");
    };
    let mrx_store::Problem::Damaged { previous_copy, .. } = problem else {
        panic!("{problem:?}");
    };
    assert!(!previous_copy);
    let kept = fs::read_to_string(dir.path().join("known_hosts.json")).unwrap();
    assert_eq!(kept, "{ damaged");

    let step = ask(&started.saver, Answer::StartWithout);
    assert!(matches!(step.found, Found::Open(_)));
    // The data is open now, so a second answer changes nothing.
    let twice = started.saver.answer(Answer::StartWithout);
    assert!(twice.blocking_recv().is_err());
    let saved = started.saver.save(Part::KnownHosts(hosts(&["a"])));
    assert_eq!(saved.blocking_recv(), Ok(Ok(())));
}

#[test]
fn an_answer_without_a_question_opens_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_owned();
    let Opened::Ready(mut store, ..) = open(&path).unwrap() else {
        panic!("a new folder");
    };
    let set = store.set_master_password_with(&MASTER.into(), &[], Kdf::MIN);
    assert!(set.is_ok());
    drop(store);
    let started = start(&path.clone(), move || open(&path));
    let step = started.first.blocking_recv().unwrap();
    assert!(matches!(step.found, Found::Locked { wrong: false }));
    // No password is known yet, so there is no conflict to decide.
    let keep = Answer::Keep(mrx_store::Keep::Vault);
    let step = ask(&started.saver, keep);
    assert!(matches!(step.found, Found::Locked { wrong: false }));
    let step = ask(&started.saver, Answer::Unlock(MASTER.into()));
    assert!(matches!(step.found, Found::Open(_)));
}

/// The disk fails while the vault makes room for the open files. Some of it can be done
/// already, so nothing that was known before may count.
#[test]
fn a_failed_choice_of_the_open_files_starts_afresh() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    for (folder, password) in [(&dir, true), (&other, false)] {
        let Opened::Ready(mut store, ..) = open(folder.path()).unwrap() else {
            panic!("a new folder");
        };
        let name = if password { "a" } else { "b" };
        store.save(Part::KnownHosts(hosts(&[name]))).unwrap();
        if password {
            let set = store.set_master_password_with(&MASTER.into(), &[], Kdf::MIN);
            assert!(set.is_ok());
        }
    }
    let name = "known_hosts.json";
    fs::copy(other.path().join(name), dir.path().join(name)).unwrap();
    let files = FailingDisk::load(dir.path()).unwrap();

    for operations in 0.. {
        let disk = Disk::new(Mutex::new(files.clone()));
        let of_store = disk.clone();
        let started = start(dir.path(), move || {
            mrx_store::open_on(Box::new(of_store.clone()), Arc::new(NoProtector))
        });
        let step = started.first.blocking_recv().unwrap();
        assert!(matches!(step.found, Found::Locked { .. }));
        let step = ask(&started.saver, Answer::Unlock(MASTER.into()));
        assert!(matches!(step.found, Found::Conflict(_)));

        let now = disk.lock().unwrap().files();
        *disk.lock().unwrap() = FailingDisk::new(now).stop_after(operations);
        let step = ask(&started.saver, Answer::Keep(mrx_store::Keep::OpenFiles));
        if let Found::Open(_) = step.found {
            assert!(operations > 1, "nothing has failed");
            return;
        }
        assert!(step.note.is_some(), "{operations}: no reason");
        // The disk works again.
        let now = disk.lock().unwrap().files();
        *disk.lock().unwrap() = FailingDisk::new(now);
        let step = ask(&started.saver, Answer::Unlock(MASTER.into()));
        let damaged = matches!(step.found, Found::DamagedVault { .. });
        assert!(
            !damaged,
            "{operations}: the vault was put away, not damaged"
        );
    }
}

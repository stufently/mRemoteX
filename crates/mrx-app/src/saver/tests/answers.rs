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

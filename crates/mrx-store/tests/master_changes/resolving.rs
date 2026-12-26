//! An answer counts only for what was asked.

use super::*;
use sha2::{Digest, Sha256};

const TREE: &str = r#"{"version": 1, "nodes": []}"#;
const ANSWERS: [Keep; 2] = [Keep::OpenFiles, Keep::Vault];

fn answer(
    waiting: Box<LockedStore>,
    keep: Keep,
) -> Result<Opened, (Box<LockedStore>, UnlockFailure)> {
    waiting.resolve(&MASTER.into(), keep)
}

#[test]
fn a_folder_that_has_changed_is_asked_about_again() {
    for keep in ANSWERS {
        for name in [
            "connections.json",
            "session.json.v1",
            "vault.mrx",
            "vault.mrx.bak",
        ] {
            let (dir, ..) = returned();
            let waiting = conflict(start(dir.path()));
            let content = if name.starts_with("vault") {
                let sums = mrx_store::Sums::new();
                vault_with(&mrx_store::vault_to_json(&example().0, &sums).unwrap())
            } else {
                TREE.into()
            };
            fs::write(dir.path().join(name), content).unwrap();
            let before = files(dir.path());
            let (waiting, failure) = answer(waiting, keep).err().unwrap();
            assert!(
                matches!(&failure, UnlockFailure::Conflict { files } if files.len() >= 8),
                "{failure:?}"
            );
            assert!(files(dir.path()) == before, "{name}");
            // Now this is the question.
            assert!(answer(waiting, keep).is_ok(), "{name}");
        }
    }
}

#[test]
fn without_a_question_there_is_no_answer() {
    for keep in ANSWERS {
        let (dir, ..) = returned();
        let before = files(dir.path());
        let (waiting, failure) = answer(locked(start(dir.path())), keep).err().unwrap();
        assert!(matches!(failure, UnlockFailure::Conflict { .. }));
        assert!(files(dir.path()) == before);

        // The question stays after a wrong password.
        let wrong = waiting.resolve(&"wrong password".into(), keep);
        let (waiting, failure) = wrong.err().unwrap();
        assert!(matches!(failure, UnlockFailure::WrongPassword));
        assert!(files(dir.path()) == before);
        assert!(answer(waiting, keep).is_ok());

        // Nothing to decide.
        let (dir, document) = vault_folder();
        let before = files(dir.path());
        let opened = answer(locked(start(dir.path())), keep).ok().unwrap();
        assert!(ready(opened).1 == document);
        assert!(files(dir.path()) == before);
    }
}

/// A person took the open files away: the vault opens, whatever the answer was.
#[test]
fn a_conflict_that_is_gone_is_not_answered() {
    let (dir, document, _) = returned();
    let waiting = conflict(start(dir.path()));
    for name in files(dir.path()).keys() {
        if !name.starts_with("vault") {
            fs::remove_file(dir.path().join(name)).unwrap();
        }
    }
    let before = files(dir.path());
    let (store, read, _) = ready(answer(waiting, Keep::OpenFiles).ok().unwrap());
    assert!(read == document && store.has_master_password());
    assert!(files(dir.path()) == before);
}

/// The vault may only go if the open files can take its place.
#[test]
fn open_files_of_a_newer_program_are_not_chosen() {
    let (dir, document, _) = returned();
    let newer = r#"{"version": 2, "future": []}"#;
    fs::write(dir.path().join("session.json"), newer).unwrap();
    let before = files(dir.path());
    let waiting = conflict(start(dir.path()));
    let (waiting, failure) = answer(waiting, Keep::OpenFiles).err().unwrap();
    assert!(
        matches!(
            failure,
            UnlockFailure::Newer {
                file: DataFile::Session,
                version: 2
            }
        ),
        "{failure:?}"
    );
    assert!(files(dir.path()) == before);
    let (_, read, _) = ready(answer(waiting, Keep::Vault).ok().unwrap());
    assert!(read == document);
    let kept = named(&files(dir.path()), "session.json.outside-");
    assert!(kept.contains(&newer.as_bytes().to_vec()));
}

#[test]
fn every_kind_of_open_file_is_put_away() {
    let (dir, document) = vault_folder();
    let long = vec![b' '; mrx_store::MAX_FILE + 1];
    let path = |name: &str| dir.path().join(name);
    fs::write(path("known_hosts.json"), &long).unwrap();
    fs::write(path("connections.json.new"), TREE).unwrap();
    fs::write(path("connections.json.v1"), "older").unwrap();
    fs::write(path("session.json.new"), "{").unwrap();
    let waiting = conflict(start(dir.path()));
    let (_, read, warnings) = ready(answer(waiting, Keep::Vault).ok().unwrap());
    assert!(read == document);
    assert_eq!(warnings, []);
    let after = files(dir.path());
    assert_eq!(after.len(), 5);
    assert!(named(&after, "known_hosts.json.outside-") == [long]);
    let trees = named(&after, "connections.json.outside-");
    assert!(trees.len() == 2);
    assert!(trees.contains(&TREE.into()) && trees.contains(&b"older".to_vec()));
}

/// It has the list of the open files, but it would put other content in the place of the
/// vault. Only the end of turning off does that, with the same content.
#[test]
fn an_unfinished_vault_with_other_content_is_no_answer() {
    let (dir, _, newer) = returned();
    let before = files(dir.path());
    let sealed = mrx_store::read_header(&before["vault.mrx"]).unwrap();
    let key = mrx_store::unwrap_with_password(sealed.slot(), &MASTER.into()).unwrap();
    let open = before.iter().filter(|(name, _)| !name.starts_with("vault"));
    let sums = open
        .map(|(name, content)| (name.clone(), Sha256::digest(content).into()))
        .collect();
    let json = mrx_store::vault_to_json(&newer, &sums).unwrap();
    let content = mrx_store::Content::Vault;
    let other = mrx_store::seal(content, sealed.slot(), &key, &json).unwrap();
    fs::write(dir.path().join("vault.mrx.new"), other).unwrap();
    let before = files(dir.path());
    conflict(start(dir.path()));
    assert!(files(dir.path()) == before);
}

/// A damaged open file is a question of its own, and both vaults are kept.
#[test]
fn a_damaged_open_file_is_asked_about_after_the_answer() {
    let (dir, ..) = returned();
    fs::write(dir.path().join("connections.json"), "{").unwrap();
    let waiting = conflict(start(dir.path()));
    let question = recovery(answer(waiting, Keep::OpenFiles).ok().unwrap());
    let file = DataFile::Connections;
    let previous_copy = true;
    let expected = mrx_store::Problem::Damaged {
        file,
        previous_copy,
    };
    assert_eq!(question.problem(), &expected);
    assert_eq!(named(&files(dir.path()), "vault.mrx.outside-").len(), 2);
    assert!(question.use_previous_copy().is_ok());
}
